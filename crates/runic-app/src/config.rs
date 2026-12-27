//! Typed, versioned TOML configuration and private XDG machine-local state.
use crate::{document::Temporary, platform};
use runic_edit::Mode;
use std::{
    collections::HashSet,
    fs::{self, DirBuilder, File, Permissions},
    io::{self, Error, ErrorKind, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

pub const CONFIG_VERSION: u32 = 1;
const STATE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn to_dark_override(self) -> Option<bool> {
        match self {
            Self::System => None,
            Self::Light => Some(false),
            Self::Dark => Some(true),
        }
    }

    pub fn from_dark_override(dark: Option<bool>) -> Self {
        match dark {
            None => Self::System,
            Some(false) => Self::Light,
            Some(true) => Self::Dark,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "system" => Ok(Self::System),
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            other => Err(format!(
                "Invalid appearance.theme {other:?} (expected \"system\", \"light\", or \"dark\")"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModePreference {
    #[default]
    LivePreview,
    Markdown,
}

impl ModePreference {
    pub fn to_mode(self) -> Mode {
        match self {
            Self::LivePreview => Mode::Hybrid,
            Self::Markdown => Mode::Source,
        }
    }

    pub fn from_mode(mode: Mode) -> Self {
        match mode {
            Mode::Hybrid => Self::LivePreview,
            Mode::Source => Self::Markdown,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::LivePreview => "live_preview",
            Self::Markdown => "markdown",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "live_preview" => Ok(Self::LivePreview),
            "markdown" => Ok(Self::Markdown),
            other => Err(format!(
                "Invalid editor.mode {other:?} (expected \"live_preview\" or \"markdown\")"
            )),
        }
    }
}

/// Partial preference layer loaded from a global or workspace `config.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigLayer {
    pub theme: Option<ThemePreference>,
    pub mode: Option<ModePreference>,
    pub restore: Option<bool>,
    pub motion: Option<bool>,
    pub effects: Option<bool>,
    pub sidebar_visible: Option<bool>,
}

/// Resolved preferences after merging defaults → global → workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveConfig {
    pub theme: ThemePreference,
    pub mode: ModePreference,
    pub restore: bool,
    pub motion: bool,
    pub effects: bool,
    pub sidebar_visible: bool,
}

impl Default for EffectiveConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            mode: ModePreference::LivePreview,
            restore: true,
            motion: true,
            effects: true,
            sidebar_visible: true,
        }
    }
}

impl EffectiveConfig {
    pub fn resolve(global: Option<&ConfigLayer>, workspace: Option<&ConfigLayer>) -> Self {
        let mut out = Self::default();
        for layer in [global, workspace].into_iter().flatten() {
            if let Some(value) = layer.restore {
                out.restore = value;
            }
            if let Some(theme) = layer.theme {
                out.theme = theme;
            }
            if let Some(mode) = layer.mode {
                out.mode = mode;
            }
            if let Some(value) = layer.motion {
                out.motion = value;
            }
            if let Some(value) = layer.effects {
                out.effects = value;
            }
            if let Some(sidebar) = layer.sidebar_visible {
                out.sidebar_visible = sidebar;
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LayerStatus {
    #[default]
    Missing,
    Loaded(ConfigLayer),
    Invalid(String),
}

impl LayerStatus {
    pub fn layer(&self) -> Option<&ConfigLayer> {
        match self {
            Self::Loaded(layer) => Some(layer),
            Self::Missing | Self::Invalid(_) => None,
        }
    }
}

impl ConfigLayer {
    pub fn parse_toml(input: &str) -> Result<Self, String> {
        if input.contains('\0') {
            return Err("Configuration contains NUL bytes".into());
        }
        let content = input.strip_prefix('\u{feff}').unwrap_or(input);
        let mut section: Option<String> = None;
        let mut seen_tables = HashSet::new();
        let mut seen_keys = HashSet::new();
        let mut version: Option<u32> = None;
        let mut layer = Self::default();

        for (idx, raw_line) in content.lines().enumerate() {
            let line_no = idx + 1;
            let line = strip_comment(raw_line)?.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                if rest.starts_with('[') {
                    return Err(format!("Line {line_no}: array tables are not supported"));
                }
                let Some(inner) = rest.strip_suffix(']') else {
                    return Err(format!("Line {line_no}: unterminated table header"));
                };
                let name = inner.trim();
                if !matches!(name, "appearance" | "editor" | "explorer" | "session") {
                    return Err(format!("Line {line_no}: unsupported section [{name}]"));
                }
                if !seen_tables.insert(name.to_owned()) {
                    return Err(format!("Line {line_no}: duplicate section [{name}]"));
                }
                section = Some(name.to_owned());
                continue;
            }

            let Some((raw_key, raw_val)) = line.split_once('=') else {
                return Err(format!("Line {line_no}: expected key = value"));
            };
            let key_part = raw_key.trim();
            if key_part.is_empty() {
                return Err(format!("Line {line_no}: missing key"));
            }
            let full_key = if let Some(sec) = &section {
                if key_part.contains('.') {
                    return Err(format!(
                        "Line {line_no}: unexpected dotted key inside [{sec}]"
                    ));
                }
                format!("{sec}.{key_part}")
            } else {
                key_part
                    .split('.')
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(".")
            };
            if !seen_keys.insert(full_key.clone()) {
                return Err(format!("Line {line_no}: duplicate key {full_key}"));
            }
            let val = raw_val.trim();
            if val.is_empty() {
                return Err(format!("Line {line_no}: missing value for {full_key}"));
            }

            match full_key.as_str() {
                "version" => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        format!("Line {line_no}: version must be a positive integer")
                    })?;
                    version = Some(parsed);
                }
                "appearance.theme" => {
                    let s = parse_toml_string(val)
                        .map_err(|e| format!("Line {line_no}: appearance.theme {e}"))?;
                    layer.theme = Some(ThemePreference::parse(&s)?);
                }
                "editor.mode" => {
                    let s = parse_toml_string(val)
                        .map_err(|e| format!("Line {line_no}: editor.mode {e}"))?;
                    layer.mode = Some(ModePreference::parse(&s)?);
                }
                "appearance.motion" => layer.motion = Some(parse_toml_bool(val)?),
                "appearance.effects" => layer.effects = Some(parse_toml_bool(val)?),
                "session.restore" => layer.restore = Some(parse_toml_bool(val)?),
                "explorer.sidebar_visible" => {
                    let b = parse_toml_bool(val)
                        .map_err(|e| format!("Line {line_no}: explorer.sidebar_visible {e}"))?;
                    layer.sidebar_visible = Some(b);
                }
                other => {
                    return Err(format!("Line {line_no}: unknown configuration key {other}"));
                }
            }
        }

        match version {
            Some(CONFIG_VERSION) => Ok(layer),
            Some(other) => Err(format!(
                "Unsupported configuration version {other} (expected {CONFIG_VERSION})"
            )),
            None => Err(format!(
                "Missing required configuration version (expected version = {CONFIG_VERSION})"
            )),
        }
    }

    pub fn to_toml(&self) -> String {
        let mut out = format!("version = {CONFIG_VERSION}\n");
        if self.theme.is_some() || self.motion.is_some() || self.effects.is_some() {
            out.push_str("\n[appearance]\n");
        }
        for (key, value) in [("motion", self.motion), ("effects", self.effects)] {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {value}\n"));
            }
        }
        if let Some(theme) = self.theme {
            out.push_str(&format!("theme = \"{}\"\n", theme.as_str()));
        }
        if let Some(mode) = self.mode {
            out.push_str("\n[editor]\n");
            out.push_str(&format!("mode = \"{}\"\n", mode.as_str()));
        }
        if let Some(value) = self.restore {
            out.push_str(&format!("\n[session]\nrestore = {value}\n"));
        }
        if let Some(sidebar) = self.sidebar_visible {
            out.push_str("\n[explorer]\n");
            out.push_str(&format!("sidebar_visible = {sidebar}\n"));
        }
        out
    }
}

pub(super) fn strip_comment(line: &str) -> Result<&str, String> {
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_basic {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_basic = false;
            }
        } else if in_literal {
            if ch == '\'' {
                in_literal = false;
            }
        } else {
            match ch {
                '"' => in_basic = true,
                '\'' => in_literal = true,
                '#' => return Ok(&line[..idx]),
                _ => {}
            }
        }
    }
    if in_basic || in_literal {
        return Err("unterminated string".into());
    }
    Ok(line)
}

pub(super) fn parse_toml_string(raw: &str) -> Result<String, String> {
    if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some(other) => return Err(format!("unsupported escape \\{other}")),
                    None => return Err("unterminated escape sequence".into()),
                }
            } else {
                out.push(ch);
            }
        }
        Ok(out)
    } else if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        if inner.contains('\'') {
            return Err("invalid literal string".into());
        }
        Ok(inner.to_owned())
    } else {
        Err("expected a quoted string".into())
    }
}

fn parse_toml_bool(raw: &str) -> Result<bool, String> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("expected true or false".into()),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct MachineState {
    version: u32,
    last_workspace: Option<Vec<u8>>,
}

/// Manages global config, workspace config, and private machine-local XDG state.
#[derive(Default)]
pub struct ConfigStore {
    global_path: Option<PathBuf>,
    pub(super) state_path: Option<PathBuf>,
    workspace_path: Option<PathBuf>,
    pub global: LayerStatus,
    pub workspace: LayerStatus,
}

impl ConfigStore {
    pub fn themes(&self) -> ([runic_edit::Theme; 2], Vec<String>) {
        crate::themes::load([self.global_path.as_deref(), self.workspace_path.as_deref()])
    }

    pub fn from_xdg() -> (Self, Option<String>) {
        let global_path = platform::config_dir().map(|d| d.join("config.toml"));
        let state_path = platform::state_dir().map(|d| d.join("state.json"));
        let mut store = Self {
            global_path,
            state_path,
            workspace_path: None,
            global: LayerStatus::Missing,
            workspace: LayerStatus::Missing,
        };
        let warning = store.reload_global();
        (store, warning)
    }

    #[cfg(test)]
    pub fn with_paths(global_path: PathBuf, state_path: PathBuf) -> (Self, Option<String>) {
        let mut store = Self {
            global_path: Some(global_path),
            state_path: Some(state_path),
            workspace_path: None,
            global: LayerStatus::Missing,
            workspace: LayerStatus::Missing,
        };
        let warning = store.reload_global();
        (store, warning)
    }

    pub fn reload_global(&mut self) -> Option<String> {
        let Some(path) = self.global_path.as_deref() else {
            self.global = LayerStatus::Missing;
            return None;
        };
        self.global = load_layer(path, false);
        match &self.global {
            LayerStatus::Invalid(msg) => Some(format!(
                "Global config ignored ({}) · {msg}. Existing file preserved.",
                path.display()
            )),
            LayerStatus::Missing | LayerStatus::Loaded(_) => None,
        }
    }

    pub fn load_workspace(&mut self, root: &Path) -> Option<String> {
        let dir = root.join(".runic");
        let path = dir.join("config.toml");
        self.workspace_path = Some(path.clone());
        if let Ok(meta) = dir.symlink_metadata()
            && !meta.is_dir()
        {
            self.workspace = LayerStatus::Invalid(".runic must be a real directory".into());
            return Some(format!(
                "Workspace config ignored ({}) · .runic must be a real directory.",
                path.display()
            ));
        }
        self.workspace = load_layer(&path, true);
        match &self.workspace {
            LayerStatus::Invalid(msg) => Some(format!(
                "Workspace config ignored ({}) · {msg}. Existing file preserved.",
                path.display()
            )),
            LayerStatus::Missing | LayerStatus::Loaded(_) => None,
        }
    }

    pub fn clear_workspace(&mut self) {
        self.workspace = LayerStatus::Missing;
        self.workspace_path = None;
    }

    pub fn effective(&self) -> EffectiveConfig {
        EffectiveConfig::resolve(self.global.layer(), self.workspace.layer())
    }

    pub fn update_preference(
        &mut self,
        in_workspace: bool,
        mutate: impl FnOnce(&mut ConfigLayer),
    ) -> Result<(), String> {
        if in_workspace {
            let Some(path) = self.workspace_path.clone() else {
                return Ok(());
            };
            if let LayerStatus::Invalid(reason) = &self.workspace {
                return Err(format!(
                    "Workspace config is malformed and was not overwritten · {reason}"
                ));
            }
            if let Some(parent) = path.parent()
                && let Ok(meta) = parent.symlink_metadata()
                && !meta.is_dir()
            {
                return Err("Cannot save workspace config · .runic is not a directory".into());
            }
            let mut layer = self.workspace.layer().cloned().unwrap_or_default();
            mutate(&mut layer);
            let toml = layer.to_toml();
            write_atomic(&path, toml.as_bytes(), 0o755, 0o644)
                .map_err(|e| format!("Cannot save workspace config {} · {e}", path.display()))?;
            self.workspace = LayerStatus::Loaded(layer);
            Ok(())
        } else {
            let Some(path) = self.global_path.clone() else {
                return Ok(());
            };
            if let LayerStatus::Invalid(reason) = &self.global {
                return Err(format!(
                    "Global config is malformed and was not overwritten · {reason}"
                ));
            }
            let mut layer = self.global.layer().cloned().unwrap_or_default();
            mutate(&mut layer);
            let toml = layer.to_toml();
            write_atomic(&path, toml.as_bytes(), 0o700, 0o600)
                .map_err(|e| format!("Cannot save global config {} · {e}", path.display()))?;
            self.global = LayerStatus::Loaded(layer);
            Ok(())
        }
    }

    pub fn load_last_workspace(&self) -> Result<Option<PathBuf>, String> {
        let Some(path) = self.state_path.as_deref() else {
            return Ok(None);
        };
        let meta = match path.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot inspect state {} · {e}", path.display())),
        };
        if !meta.is_file() || meta.mode() & 0o077 != 0 {
            return Err("Expected a private regular state file".into());
        }
        let bytes =
            fs::read(path).map_err(|e| format!("Cannot read state {} · {e}", path.display()))?;
        let state: MachineState = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Malformed state file {} · {e}", path.display()))?;
        if state.version != STATE_VERSION {
            return Err(format!("Unsupported state version {}", state.version));
        }
        let Some(raw) = state.last_workspace else {
            return Ok(None);
        };
        let ws = PathBuf::from(std::ffi::OsStr::from_bytes(&raw));
        if !ws.is_absolute() {
            return Err("Saved workspace path must be absolute".into());
        }
        Ok(Some(ws))
    }

    pub fn save_last_workspace(&self, workspace: Option<&Path>) -> Result<(), String> {
        let Some(path) = self.state_path.as_deref() else {
            return Ok(());
        };
        let state = MachineState {
            version: STATE_VERSION,
            last_workspace: workspace.map(|p| p.as_os_str().as_bytes().to_vec()),
        };
        let bytes = serde_json::to_vec(&state).map_err(|e| e.to_string())?;
        write_atomic(path, &bytes, 0o700, 0o600)
            .map_err(|e| format!("Cannot save workspace state {} · {e}", path.display()))
    }
}

fn load_layer(path: &Path, reject_symlink: bool) -> LayerStatus {
    let meta = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return LayerStatus::Missing,
        Err(e) => return LayerStatus::Invalid(e.to_string()),
    };
    if reject_symlink && !meta.is_file() {
        return LayerStatus::Invalid("Expected a regular file, not a symlink or directory".into());
    }
    if !reject_symlink && meta.file_type().is_symlink() {
        return LayerStatus::Invalid("Expected a regular file, not a symlink".into());
    }
    if !meta.is_file() {
        return LayerStatus::Invalid("Expected a regular file".into());
    }
    let content = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            return LayerStatus::Invalid("Expected valid UTF-8 TOML".into());
        }
        Err(e) => return LayerStatus::Invalid(e.to_string()),
    };
    match ConfigLayer::parse_toml(&content) {
        Ok(layer) => LayerStatus::Loaded(layer),
        Err(e) => LayerStatus::Invalid(e),
    }
}

pub(super) fn write_atomic(
    path: &Path,
    bytes: &[u8],
    dir_mode: u32,
    file_mode: u32,
) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::other("Missing parent directory"))?;
    let missing = parent
        .ancestors()
        .take_while(|p| !p.exists())
        .collect::<Vec<_>>();
    DirBuilder::new()
        .recursive(true)
        .mode(dir_mode)
        .create(parent)?;
    for created in missing {
        if let Some(p) = created.parent() {
            platform::sync_dir(&File::open(p)?)?;
        }
    }
    let parent_meta = parent.symlink_metadata()?;
    if !parent_meta.is_dir() {
        return Err(Error::other("Parent path is not a real directory"));
    }
    if let Ok(existing) = path.symlink_metadata()
        && !existing.is_file()
    {
        return Err(Error::other(
            "Refusing to overwrite a symlink or non-regular file",
        ));
    }
    let mut temp = Temporary::create(parent)?;
    temp.file.write_all(bytes)?;
    temp.file
        .set_permissions(Permissions::from_mode(file_mode))?;
    platform::sync_file(&temp.file)?;
    fs::rename(&temp.path, path)?;
    temp.cleanup = false;
    platform::sync_dir(&File::open(parent)?)
}
