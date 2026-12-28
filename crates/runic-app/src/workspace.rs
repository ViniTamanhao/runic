//! Local-directory workspace model, deterministic tree scanning, and safe filesystem operations.
use crate::platform;
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, Error},
    path::{Component, Path, PathBuf},
};

pub(super) const MAX_SCAN_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub rel: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub unreadable: bool,
    pub children: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleRow {
    pub rel: PathBuf,
    pub abs: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
    pub unreadable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovePlan {
    pub src_rel: PathBuf,
    pub dest_dir_rel: PathBuf,
    pub dst_rel: PathBuf,
    pub is_dir: bool,
    pub non_empty_dir: bool,
}

#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
    name: String,
    entries: Vec<Entry>,
    pub(super) expanded: BTreeSet<PathBuf>,
}

impl Workspace {
    pub fn open(dir: PathBuf) -> Result<(Self, Option<String>), String> {
        let canonical = fs::canonicalize(&dir)
            .map_err(|e| format!("Cannot open workspace {} · {e}", dir.display()))?;
        let meta = canonical
            .symlink_metadata()
            .map_err(|e| format!("Cannot inspect workspace {} · {e}", canonical.display()))?;
        if !meta.is_dir() {
            return Err(format!(
                "Workspace path is not a directory · {}",
                canonical.display()
            ));
        }
        // Verify we can actually read the workspace root before committing.
        fs::read_dir(&canonical)
            .map_err(|e| format!("Cannot read workspace {} · {e}", canonical.display()))?;
        let name = canonical
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| canonical.display().to_string());
        let mut ws = Self {
            root: canonical,
            name,
            entries: Vec::new(),
            expanded: BTreeSet::new(),
        };
        let warning = ws.refresh()?;
        Ok((ws, warning))
    }

    #[cfg(target_os = "linux")]
    pub(super) fn directories(&self) -> Vec<PathBuf> {
        let mut dirs = BTreeSet::new();
        collect_dirs(&self.entries, &mut dirs);
        std::iter::once(self.root.clone())
            .chain(dirs.into_iter().map(|r| self.root.join(r)))
            .collect()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn abs_path(&self, rel: &Path) -> PathBuf {
        if rel.as_os_str().is_empty() {
            self.root.clone()
        } else {
            self.root.join(rel)
        }
    }

    pub fn relative_path_cow<'a>(&self, path: &'a Path) -> Option<std::borrow::Cow<'a, Path>> {
        if let Ok(rel) = path.strip_prefix(&self.root) {
            return Some(std::borrow::Cow::Borrowed(rel));
        }
        let abs = std::path::absolute(path).ok()?;
        abs.strip_prefix(&self.root)
            .ok()
            .map(|p| std::borrow::Cow::Owned(p.to_path_buf()))
    }

    pub fn relative_path(&self, path: &Path) -> Option<PathBuf> {
        self.relative_path_cow(path)
            .map(std::borrow::Cow::into_owned)
    }

    pub fn contains_path(&self, path: &Path) -> bool {
        self.relative_path(path).is_some()
    }

    pub fn is_expanded(&self, rel: &Path) -> bool {
        self.expanded.contains(rel)
    }

    pub fn expand(&mut self, rel: &Path) {
        if self.find_entry(rel).is_some_and(|e| e.is_dir) {
            self.expanded.insert(rel.to_path_buf());
        }
    }

    pub fn expand_ancestors(&mut self, rel: &Path) {
        let mut cur = rel.parent();
        while let Some(dir) = cur {
            if dir.as_os_str().is_empty() {
                break;
            }
            self.expanded.insert(dir.to_path_buf());
            cur = dir.parent();
        }
    }

    pub fn collapse(&mut self, rel: &Path) {
        self.expanded.remove(rel);
    }

    pub fn toggle_dir(&mut self, rel: &Path) {
        if !self.expanded.remove(rel) {
            self.expand(rel);
        }
    }

    pub fn find_entry(&self, rel: &Path) -> Option<&Entry> {
        fn walk<'a>(entries: &'a [Entry], rel: &Path) -> Option<&'a Entry> {
            for entry in entries {
                if entry.rel == rel {
                    return Some(entry);
                }
                if entry.is_dir
                    && rel.starts_with(&entry.rel)
                    && let Some(found) = walk(&entry.children, rel)
                {
                    return Some(found);
                }
            }
            None
        }
        walk(&self.entries, rel)
    }

    pub fn visit_visible_rows(&self, mut f: impl FnMut(&Entry, usize, bool)) {
        fn walk(
            entries: &[Entry],
            expanded_set: &BTreeSet<PathBuf>,
            depth: usize,
            f: &mut impl FnMut(&Entry, usize, bool),
        ) {
            for entry in entries {
                let expanded = entry.is_dir && expanded_set.contains(&entry.rel);
                f(entry, depth, expanded);
                if expanded {
                    walk(&entry.children, expanded_set, depth + 1, f);
                }
            }
        }
        walk(&self.entries, &self.expanded, 0, &mut f);
    }

    pub fn visible_rows(&self) -> Vec<VisibleRow> {
        let mut rows = Vec::new();
        self.collect_rows(&self.entries, 0, &mut rows);
        rows
    }

    fn collect_rows(&self, entries: &[Entry], depth: usize, out: &mut Vec<VisibleRow>) {
        for entry in entries {
            let expanded = entry.is_dir && self.expanded.contains(&entry.rel);
            out.push(VisibleRow {
                rel: entry.rel.clone(),
                abs: self.root.join(&entry.rel),
                name: entry.name.clone(),
                depth,
                is_dir: entry.is_dir,
                expanded,
                unreadable: entry.unreadable,
            });
            if expanded {
                self.collect_rows(&entry.children, depth + 1, out);
            }
        }
    }

    pub fn refresh(&mut self) -> Result<Option<String>, String> {
        let meta = self
            .root
            .symlink_metadata()
            .map_err(|e| format!("Workspace unavailable {} · {e}", self.root.display()))?;
        if !meta.is_dir() {
            return Err(format!(
                "Workspace is no longer a directory · {}",
                self.root.display()
            ));
        }
        let mut warnings = Vec::new();
        let entries = scan_dir(&self.root, Path::new(""), 0, &mut warnings)
            .map_err(|e| format!("Cannot read workspace {} · {e}", self.root.display()))?;
        let mut valid_dirs = BTreeSet::new();
        collect_dirs(&entries, &mut valid_dirs);
        self.expanded.retain(|p| valid_dirs.contains(p));
        self.entries = entries;
        Ok(if warnings.is_empty() {
            None
        } else {
            Some(warnings.join("; "))
        })
    }

    pub fn create_untitled(
        &mut self,
        parent: &Path,
        folder: bool,
    ) -> Result<(PathBuf, Option<String>), String> {
        let dir = self.resolve_parent_dir(parent)?;
        let (base, extension) = if folder {
            ("Untitled Folder", "")
        } else {
            ("Untitled", ".md")
        };
        for n in 1..=10000 {
            let suffix = if n == 1 {
                String::new()
            } else {
                format!(" {n}")
            };
            let name = format!("{base}{suffix}{extension}");
            let path = dir.join(&name);
            if path.symlink_metadata().is_ok() {
                continue;
            }
            // Exclusive creation remains authoritative if a writer wins the race.
            let result = if folder {
                self.create_dir(parent, &name)
            } else {
                self.create_file(parent, &name)
            };
            if result.is_ok() || path.symlink_metadata().is_err() {
                return result;
            }
        }
        Err("No available Untitled name".into())
    }

    pub fn create_file(
        &mut self,
        parent_rel: &Path,
        raw_name: &str,
    ) -> Result<(PathBuf, Option<String>), String> {
        let file_name = normalize_markdown_name(raw_name)?;
        let parent_abs = self.resolve_parent_dir(parent_rel)?;
        let target_abs = parent_abs.join(&file_name);
        if target_abs.symlink_metadata().is_ok() {
            return Err(format!("File already exists · {file_name}"));
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target_abs)
            .map_err(|e| format!("Cannot create {file_name} · {e}"))?;
        let mut warning = None;
        if let Err(e) = platform::sync_file(&file) {
            warning = Some(format!(
                "Created {file_name}, durability uncertain (file sync failed · {e})"
            ));
        } else if let Err(e) = sync_dir(&parent_abs) {
            warning = Some(format!(
                "Created {file_name}, durability uncertain (parent sync failed · {e})"
            ));
        }
        let rel = if parent_rel.as_os_str().is_empty() {
            PathBuf::from(file_name)
        } else {
            parent_rel.join(file_name)
        };
        self.expand_ancestors(&rel);
        let _ = self.refresh();
        Ok((rel, warning))
    }

    pub fn create_dir(
        &mut self,
        parent_rel: &Path,
        raw_name: &str,
    ) -> Result<(PathBuf, Option<String>), String> {
        let dir_name = validate_dir_name(raw_name)?;
        let parent_abs = self.resolve_parent_dir(parent_rel)?;
        let target_abs = parent_abs.join(&dir_name);
        if target_abs.symlink_metadata().is_ok() {
            return Err(format!("Folder already exists · {dir_name}"));
        }
        fs::create_dir(&target_abs)
            .map_err(|e| format!("Cannot create folder {dir_name} · {e}"))?;
        let warning = sync_dir(&parent_abs).err().map(|e| {
            format!("Created folder {dir_name}, durability uncertain (parent sync failed · {e})")
        });
        let rel = if parent_rel.as_os_str().is_empty() {
            PathBuf::from(dir_name)
        } else {
            parent_rel.join(dir_name)
        };
        self.expand_ancestors(&rel);
        let _ = self.refresh();
        Ok((rel, warning))
    }

    pub fn rename_entry(
        &mut self,
        rel: &Path,
        raw_new_name: &str,
    ) -> Result<(PathBuf, PathBuf, PathBuf, Option<String>), String> {
        self.rename_entry_with_sync(rel, raw_new_name, sync_dir)
    }

    fn rename_entry_with_sync(
        &mut self,
        rel: &Path,
        raw_new_name: &str,
        sync: impl Fn(&Path) -> io::Result<()>,
    ) -> Result<(PathBuf, PathBuf, PathBuf, Option<String>), String> {
        let (src_abs, is_dir) = self.resolve_existing(rel)?;
        let new_name = if is_dir {
            validate_dir_name(raw_new_name)?
        } else {
            normalize_markdown_name(raw_new_name)?
        };
        let parent_rel = rel.parent().unwrap_or(Path::new(""));
        let dst_rel = if parent_rel.as_os_str().is_empty() {
            PathBuf::from(&new_name)
        } else {
            parent_rel.join(&new_name)
        };
        if dst_rel == rel {
            return Err("Name is unchanged".into());
        }
        let parent_abs = self.resolve_parent_dir(parent_rel)?;
        let dst_abs = parent_abs.join(&new_name);
        rename_noreplace(&src_abs, &dst_abs)
            .map_err(|e| format!("Cannot rename to {new_name} · {e}"))?;
        let warning = sync(&parent_abs).err().map(|e| {
            format!("Renamed to {new_name}, durability uncertain (parent sync failed · {e})")
        });
        self.remap_expanded(rel, &dst_rel);
        let _ = self.refresh();
        Ok((src_abs, dst_abs, dst_rel, warning))
    }

    /// Fast in-memory check for drag-over feedback without touching the filesystem.
    pub fn can_accept_drop(&self, src_rel: &Path, src_is_dir: bool, dest_dir_rel: &Path) -> bool {
        if src_rel.as_os_str().is_empty() || self.find_entry(src_rel).is_none() {
            return false;
        }
        if !dest_dir_rel.as_os_str().is_empty()
            && !self.find_entry(dest_dir_rel).is_some_and(|e| e.is_dir)
        {
            return false;
        }
        if src_is_dir && (dest_dir_rel == src_rel || dest_dir_rel.starts_with(src_rel)) {
            return false;
        }
        let current_parent = src_rel.parent().unwrap_or(Path::new(""));
        if current_parent == dest_dir_rel {
            return false;
        }
        let Some(file_name) = src_rel.file_name() else {
            return false;
        };
        let dst_rel = if dest_dir_rel.as_os_str().is_empty() {
            PathBuf::from(file_name)
        } else {
            dest_dir_rel.join(file_name)
        };
        self.find_entry(&dst_rel).is_none()
    }

    /// Authoritatively validate a move against the filesystem without mutating disk,
    /// including checking whether a directory contains any entry (hidden or non-Markdown).
    pub fn inspect_move(&self, rel: &Path, raw_dest_dir: &str) -> Result<MovePlan, String> {
        let (src_abs, is_dir) = self.resolve_existing(rel)?;
        let dest_dir_rel = validate_rel_dir(raw_dest_dir)?;
        if is_dir && (dest_dir_rel == rel || dest_dir_rel.starts_with(rel)) {
            return Err("Cannot move a folder into itself".into());
        }
        let dest_dir_abs = self.resolve_parent_dir(&dest_dir_rel)?;
        let file_name = rel
            .file_name()
            .ok_or_else(|| "Invalid source path".to_owned())?;
        let dst_rel = if dest_dir_rel.as_os_str().is_empty() {
            PathBuf::from(file_name)
        } else {
            dest_dir_rel.join(file_name)
        };
        if dst_rel == rel {
            return Err("Item is already in that folder".into());
        }
        let dst_abs = dest_dir_abs.join(file_name);
        if dst_abs.symlink_metadata().is_ok() {
            return Err("Target already exists. Choose another name".into());
        }
        let non_empty_dir = if is_dir {
            match fs::read_dir(&src_abs) {
                Ok(mut entries) => entries.next().is_some(),
                Err(_) => true,
            }
        } else {
            false
        };
        Ok(MovePlan {
            src_rel: rel.to_path_buf(),
            dest_dir_rel,
            dst_rel,
            is_dir,
            non_empty_dir,
        })
    }

    pub fn move_entry(
        &mut self,
        rel: &Path,
        raw_dest_dir: &str,
    ) -> Result<(PathBuf, PathBuf, PathBuf, Option<String>), String> {
        let (src_abs, is_dir) = self.resolve_existing(rel)?;
        let dest_dir_rel = validate_rel_dir(raw_dest_dir)?;
        if is_dir && (dest_dir_rel == rel || dest_dir_rel.starts_with(rel)) {
            return Err("Cannot move a folder into itself".into());
        }
        let dest_dir_abs = self.resolve_parent_dir(&dest_dir_rel)?;
        let file_name = rel
            .file_name()
            .ok_or_else(|| "Invalid source path".to_owned())?;
        let dst_rel = if dest_dir_rel.as_os_str().is_empty() {
            PathBuf::from(file_name)
        } else {
            dest_dir_rel.join(file_name)
        };
        if dst_rel == rel {
            return Err("Item is already in that folder".into());
        }
        let dst_abs = dest_dir_abs.join(file_name);
        rename_noreplace(&src_abs, &dst_abs)
            .map_err(|e| format!("Cannot move {} · {e}", rel.display()))?;
        let mut warning = None;
        if let Some(src_parent) = src_abs.parent()
            && let Err(e) = sync_dir(src_parent)
        {
            warning = Some(format!(
                "Moved {}, durability uncertain (source sync failed · {e})",
                rel.display()
            ));
        } else if let Err(e) = sync_dir(&dest_dir_abs) {
            warning = Some(format!(
                "Moved {}, durability uncertain (destination sync failed · {e})",
                rel.display()
            ));
        }
        self.remap_expanded(rel, &dst_rel);
        self.expand_ancestors(&dst_rel);
        let _ = self.refresh();
        Ok((src_abs, dst_abs, dst_rel, warning))
    }

    pub fn delete_entry(&mut self, rel: &Path) -> Result<(PathBuf, Option<String>), String> {
        let (target_abs, _) = self.resolve_existing(rel)?;
        let parent_abs = target_abs
            .parent()
            .ok_or_else(|| "Cannot delete workspace root".to_owned())?
            .to_path_buf();
        remove_entry_safe(&target_abs)
            .map_err(|e| format!("Cannot delete {} · {e}", rel.display()))?;
        let warning = sync_dir(&parent_abs).err().map(|e| {
            format!(
                "Deleted {}, durability uncertain (parent sync failed · {e})",
                rel.display()
            )
        });
        self.expanded.retain(|p| p != rel && !p.starts_with(rel));
        let _ = self.refresh();
        Ok((target_abs, warning))
    }

    fn remap_expanded(&mut self, old_rel: &Path, new_rel: &Path) {
        let updated = self
            .expanded
            .iter()
            .map(|p| {
                if p == old_rel {
                    new_rel.to_path_buf()
                } else if let Ok(suffix) = p.strip_prefix(old_rel) {
                    new_rel.join(suffix)
                } else {
                    p.clone()
                }
            })
            .collect();
        self.expanded = updated;
    }

    fn resolve_parent_dir(&self, rel_dir: &Path) -> Result<PathBuf, String> {
        let root_meta = self
            .root
            .symlink_metadata()
            .map_err(|e| format!("Workspace root unavailable · {e}"))?;
        if !root_meta.is_dir() {
            return Err("Workspace root is not a directory".into());
        }
        let mut cur = self.root.clone();
        for comp in rel_dir.components() {
            let name = match comp {
                Component::Normal(s) => s
                    .to_str()
                    .ok_or_else(|| "Invalid UTF-8 path segment".to_owned())?,
                _ => return Err("Path escapes workspace".into()),
            };
            validate_segment_basic(name)?;
            cur.push(name);
            let meta = cur
                .symlink_metadata()
                .map_err(|e| format!("Folder {} unavailable · {e}", rel_dir.display()))?;
            if meta.file_type().is_symlink() {
                return Err("Symlink traversal is not allowed".into());
            }
            if !meta.is_dir() {
                return Err(format!("Target {} is not a directory", rel_dir.display()));
            }
        }
        Ok(cur)
    }

    fn resolve_existing(&self, rel: &Path) -> Result<(PathBuf, bool), String> {
        if rel.as_os_str().is_empty() {
            return Err("Cannot modify workspace root".into());
        }
        let mut comps = rel.components().peekable();
        let mut cur = self.root.clone();
        while let Some(comp) = comps.next() {
            let name = match comp {
                Component::Normal(s) => s
                    .to_str()
                    .ok_or_else(|| "Invalid UTF-8 path segment".to_owned())?,
                _ => return Err("Path escapes workspace".into()),
            };
            validate_segment_basic(name)?;
            cur.push(name);
            let meta = cur
                .symlink_metadata()
                .map_err(|e| format!("Path {} unavailable · {e}", rel.display()))?;
            if meta.file_type().is_symlink() {
                return Err("Symlinks are not supported in workspace operations".into());
            }
            let is_last = comps.peek().is_none();
            if is_last {
                if meta.is_dir() {
                    return Ok((cur, true));
                }
                if meta.is_file() {
                    return Ok((cur, false));
                }
                return Err("Unsupported filesystem entry".into());
            } else if !meta.is_dir() {
                return Err("Intermediate path component is not a directory".into());
            }
        }
        Err("Invalid empty path".into())
    }
}

pub fn is_supported_markdown(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("md")
                || ext.eq_ignore_ascii_case("markdown")
                || ext.eq_ignore_ascii_case("mdown")
        })
}

pub fn remap_path_after_move(doc_path: &Path, old_abs: &Path, new_abs: &Path) -> Option<PathBuf> {
    if doc_path == old_abs {
        Some(new_abs.to_path_buf())
    } else if let Ok(suffix) = doc_path.strip_prefix(old_abs) {
        Some(new_abs.join(suffix))
    } else {
        None
    }
}

pub fn path_affected_by_delete(doc_path: &Path, deleted_abs: &Path) -> bool {
    doc_path == deleted_abs || doc_path.starts_with(deleted_abs)
}

pub(super) fn validate_segment_basic(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Name cannot be empty".into());
    }
    if name == "." || name == ".." {
        return Err("Invalid path segment".into());
    }
    if name == ".runic" || name.starts_with('.') {
        return Err("Hidden names and .runic are reserved".into());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err("Name contains invalid path characters".into());
    }
    if name.chars().any(char::is_control) {
        return Err("Name contains control characters".into());
    }
    Ok(())
}

fn validate_dir_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    validate_segment_basic(trimmed)?;
    Ok(trimmed.to_owned())
}

fn normalize_markdown_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    validate_segment_basic(trimmed)?;
    if Path::new(trimmed).extension().is_none() {
        if trimmed.ends_with('.') {
            return Err("File name cannot end with a dot".into());
        }
        Ok(format!("{trimmed}.md"))
    } else if is_supported_markdown(trimmed) {
        Ok(trimmed.to_owned())
    } else {
        Err("Unsupported file type. Use .md, .markdown, or .mdown".into())
    }
}

fn validate_rel_dir(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return Ok(PathBuf::new());
    }
    if trimmed.contains('\\') || trimmed.contains('\0') {
        return Err("Destination contains invalid path characters".into());
    }
    if trimmed.starts_with('/') {
        return Err("Destination must be relative to the workspace root".into());
    }
    let trimmed = trimmed.trim_end_matches('/');
    let mut out = PathBuf::new();
    for seg in trimmed.split('/') {
        validate_segment_basic(seg)?;
        out.push(seg);
    }
    Ok(out)
}

fn scan_dir(
    abs_dir: &Path,
    rel_dir: &Path,
    depth: usize,
    warnings: &mut Vec<String>,
) -> io::Result<Vec<Entry>> {
    if depth >= MAX_SCAN_DEPTH {
        warnings.push(format!(
            "Skipped deeply nested folder {}",
            rel_dir.display()
        ));
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(abs_dir)? {
        let item = match item {
            Ok(i) => i,
            Err(e) => {
                warnings.push(format!("Unreadable entry in {} · {e}", rel_dir.display()));
                continue;
            }
        };
        let os_name = item.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if name == ".runic" || name.starts_with('.') {
            continue;
        }
        let abs = item.path();
        let meta = match abs.symlink_metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let rel = if rel_dir.as_os_str().is_empty() {
            PathBuf::from(name)
        } else {
            rel_dir.join(name)
        };
        if meta.is_dir() {
            let (children, unreadable) = match scan_dir(&abs, &rel, depth + 1, warnings) {
                Ok(c) => (c, false),
                Err(e) => {
                    warnings.push(format!("Cannot read {} · {e}", rel.display()));
                    (Vec::new(), true)
                }
            };
            entries.push(Entry {
                rel,
                name: name.to_owned(),
                is_dir: true,
                unreadable,
                children,
            });
        } else if meta.is_file() && is_supported_markdown(name) {
            entries.push(Entry {
                rel,
                name: name.to_owned(),
                is_dir: false,
                unreadable: false,
                children: Vec::new(),
            });
        }
    }
    entries.sort_by(|a, b| {
        (!a.is_dir)
            .cmp(&(!b.is_dir))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(entries)
}

fn collect_dirs(entries: &[Entry], out: &mut BTreeSet<PathBuf>) {
    for entry in entries {
        if entry.is_dir {
            out.insert(entry.rel.clone());
            collect_dirs(&entry.children, out);
        }
    }
}

fn rename_noreplace(src: &Path, dst: &Path) -> io::Result<()> {
    platform::rename_noreplace(src, dst, "Target already exists. Choose another name")
}

fn remove_entry_safe(target: &Path) -> io::Result<()> {
    let meta = target.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        return Err(Error::other("Refusing to traverse symlink"));
    }
    if meta.is_file() {
        return fs::remove_file(target);
    }
    if !meta.is_dir() {
        return Err(Error::other("Unsupported filesystem entry"));
    }
    for entry in fs::read_dir(target)? {
        let entry = entry?;
        let child = entry.path();
        let child_meta = child.symlink_metadata()?;
        if child_meta.file_type().is_symlink() || child_meta.is_file() {
            fs::remove_file(&child)?;
        } else if child_meta.is_dir() {
            remove_entry_safe(&child)?;
        } else {
            return Err(Error::other("Unsupported filesystem entry inside folder"));
        }
    }
    fs::remove_dir(target)
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    platform::sync_dir(&File::open(dir)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn post_rename_sync_failure_still_reconciles_state() {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "runic-ws-sync-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("notes")).unwrap();
        fs::write(dir.join("notes/old.md"), "hello").unwrap();

        let (mut ws, _) = Workspace::open(dir.clone()).unwrap();
        ws.expand(Path::new("notes"));
        let (old_abs, new_abs, new_rel, warning) = ws
            .rename_entry_with_sync(Path::new("notes/old.md"), "new.md", |_| {
                Err(Error::other("injected dir sync failure"))
            })
            .unwrap();
        assert_eq!(old_abs, ws.root().join("notes/old.md"));
        assert_eq!(new_abs, ws.root().join("notes/new.md"));
        assert_eq!(new_rel, PathBuf::from("notes/new.md"));
        assert!(warning.is_some_and(|w| w.contains("durability uncertain")));
        assert!(ws.find_entry(Path::new("notes/new.md")).is_some());
        assert!(ws.find_entry(Path::new("notes/old.md")).is_none());

        fs::remove_dir_all(dir).unwrap();
    }
}
