//! Narrow operating-system boundary for filesystem safety, durability, storage paths, and shortcuts.
use rune::{Key, KeyEvent};
use rustix::fs::{CWD, OFlags, RenameFlags, renameat_with};
use std::{
    fs::File,
    io::{self, Error, ErrorKind},
    path::{Path, PathBuf},
};

#[cfg(target_os = "macos")]
pub const PRIMARY_MOD_LABEL: &str = "⌘";
#[cfg(not(target_os = "macos"))]
pub const PRIMARY_MOD_LABEL: &str = "Ctrl+";

/// Tab cycling shortcut policy.
/// On macOS, Command+Tab is reserved by the OS app switcher, so tab cycling uses Ctrl+Tab.
pub fn is_tab_cycle_shortcut(event: &KeyEvent) -> bool {
    if !matches!(event.key, Key::Tab) || event.mods.alt {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        event.mods.ctrl && !event.mods.cmd
    }
    #[cfg(not(target_os = "macos"))]
    {
        event.mods.ctrl || event.mods.cmd
    }
}

/// Global application configuration directory (contains `config.toml`).
/// On Linux: `$XDG_CONFIG_HOME/runic` or `~/.config/runic`.
/// On macOS: `$XDG_CONFIG_HOME/runic` if explicitly set (for isolated tests), otherwise
/// `~/Library/Application Support/Runic/config`.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let base = std::fs::canonicalize(&dir).unwrap_or(dir);
        return Some(base.join("runic"));
    }
    let home = std::env::home_dir().filter(|p| p.is_absolute())?;
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library/Application Support/Runic/config"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(home.join(".config/runic"))
    }
}

/// Private machine-local application state directory (contains `state.toml`, `sessions/`, `recovery/`).
/// On Linux: `$XDG_STATE_HOME/runic` or `~/.local/state/runic`.
/// On macOS: `$XDG_STATE_HOME/runic` if explicitly set (for isolated tests), otherwise
/// `~/Library/Application Support/Runic/state`.
pub fn state_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let base = std::fs::canonicalize(&dir).unwrap_or(dir);
        return Some(base.join("runic"));
    }
    let home = std::env::home_dir().filter(|p| p.is_absolute())?;
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library/Application Support/Runic/state"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(home.join(".local/state/runic"))
    }
}

/// Flush file data and metadata to durable storage.
/// On macOS, requests `F_FULLFSYNC` and falls back to `fsync` only when the volume reports
/// `ENOTSUP`, `EINVAL`, or `ENOTTY`.
pub fn sync_file(file: &File) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        match rustix::fs::fcntl_fullfsync(file) {
            Ok(()) => Ok(()),
            Err(
                rustix::io::Errno::NOTSUP | rustix::io::Errno::INVAL | rustix::io::Errno::NOTTY,
            ) => file.sync_all(),
            Err(e) => Err(e.into()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        file.sync_all()
    }
}

/// Flush directory entries to durable storage.
pub fn sync_dir(dir: &File) -> io::Result<()> {
    sync_file(dir)
}

/// Open a path without following any symbolic link in any path component.
pub fn open_regular_path(path: &Path, flags: OFlags) -> io::Result<File> {
    #[cfg(target_os = "linux")]
    {
        Ok(rustix::fs::openat2(
            CWD,
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | flags,
            rustix::fs::Mode::empty(),
            rustix::fs::ResolveFlags::NO_SYMLINKS,
        )?
        .into())
    }
    #[cfg(target_os = "macos")]
    {
        Ok(rustix::fs::openat(
            CWD,
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW_ANY | flags,
            rustix::fs::Mode::empty(),
        )?
        .into())
    }
}

/// Atomically install `src` at `dst`, refusing to overwrite an existing destination.
pub fn rename_noreplace(src: &Path, dst: &Path, exist_message: &str) -> io::Result<()> {
    renameat_with(CWD, src, CWD, dst, RenameFlags::NOREPLACE).map_err(|e| match e {
        rustix::io::Errno::EXIST => Error::new(ErrorKind::AlreadyExists, exist_message),
        rustix::io::Errno::NOTSUP | rustix::io::Errno::NOSYS => Error::new(
            ErrorKind::Unsupported,
            "Filesystem does not support exclusive atomic rename",
        ),
        other => other.into(),
    })
}

/// Atomically swap `src` and `dst` so a concurrent writer's entry remains recoverable at `src`.
pub fn rename_exchange(src: &Path, dst: &Path) -> io::Result<()> {
    renameat_with(CWD, src, CWD, dst, RenameFlags::EXCHANGE).map_err(|e| match e {
        rustix::io::Errno::NOTSUP | rustix::io::Errno::NOSYS => Error::new(
            ErrorKind::Unsupported,
            "Filesystem does not support atomic rename exchange. Use Save As",
        ),
        other => other.into(),
    })
}

/// Verify that replacing `a` with `b` will not silently strip extended attributes, ACLs,
/// SELinux labels (Linux), or resource forks (macOS).
pub fn compatible_metadata(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        fn label(path: &Path) -> io::Result<Option<Vec<u8>>> {
            let mut names = [0u8; 4096];
            let size = match rustix::fs::listxattr(path, &mut names[..]) {
                Ok(n) => n,
                Err(rustix::io::Errno::NOTSUP) => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            let mut label = None;
            for name in names[..size].split(|b| *b == 0).filter(|n| !n.is_empty()) {
                if name != b"security.selinux" {
                    return Err(Error::other("Extended attributes or ACLs. Use Save As"));
                }
                let mut value = [0; 4096];
                let len = rustix::fs::getxattr(path, "security.selinux", &mut value[..])?;
                label = Some(value[..len].to_vec());
            }
            Ok(label)
        }
        if label(a)? != label(b)? {
            return Err(Error::other("Cannot preserve SELinux label. Use Save As"));
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        for path in [a, b] {
            let file = open_regular_path(path, OFlags::empty())?;
            let xattr_len = match rustix::fs::flistxattr_query(&file) {
                Ok(n) => n,
                Err(rustix::io::Errno::NOTSUP) => 0,
                Err(e) => return Err(e.into()),
            };
            if xattr_len > 0 {
                return Err(Error::other(
                    "Extended attributes or resource forks. Use Save As",
                ));
            }
            if has_extended_acl(&file)? {
                return Err(Error::other("Extended ACLs. Use Save As"));
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn has_extended_acl(file: &File) -> io::Result<bool> {
    use std::os::fd::AsRawFd;

    const ACL_TYPE_EXTENDED: i32 = 0x0000_0100;
    const ACL_FIRST_ENTRY: i32 = 0;

    unsafe extern "C" {
        fn acl_get_fd_np(fd: i32, acl_type: i32) -> *mut std::ffi::c_void;
        fn acl_get_entry(
            acl: *mut std::ffi::c_void,
            entry_id: i32,
            entry_p: *mut *mut std::ffi::c_void,
        ) -> i32;
        fn acl_free(obj: *mut std::ffi::c_void) -> i32;
    }

    // SAFETY: `file` is a valid open descriptor for the duration of the call.
    let acl = unsafe { acl_get_fd_np(file.as_raw_fd(), ACL_TYPE_EXTENDED) };
    if acl.is_null() {
        let err = Error::last_os_error();
        return match err.raw_os_error() {
            Some(code)
                if code == rustix::io::Errno::NOENT.raw_os_error()
                    || code == rustix::io::Errno::NOTSUP.raw_os_error() =>
            {
                Ok(false)
            }
            _ => Err(err),
        };
    }
    let mut entry: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: `acl` is non-null and owned until `acl_free`.
    let has_entry = unsafe { acl_get_entry(acl, ACL_FIRST_ENTRY, &mut entry) == 0 };
    // SAFETY: `acl` was returned by `acl_get_fd_np`.
    unsafe {
        acl_free(acl);
    }
    Ok(has_entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn tab_cycle_respects_platform_modifier_policy() {
        let ctrl_tab = KeyEvent {
            key: Key::Tab,
            mods: Mods {
                ctrl: true,
                ..Mods::default()
            },
        };
        let cmd_tab = KeyEvent {
            key: Key::Tab,
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        };
        let alt_ctrl_tab = KeyEvent {
            key: Key::Tab,
            mods: Mods {
                ctrl: true,
                alt: true,
                ..Mods::default()
            },
        };
        assert!(is_tab_cycle_shortcut(&ctrl_tab));
        assert!(!is_tab_cycle_shortcut(&alt_ctrl_tab));
        if cfg!(target_os = "macos") {
            assert!(!is_tab_cycle_shortcut(&cmd_tab));
            assert_eq!(PRIMARY_MOD_LABEL, "⌘");
        } else {
            assert!(is_tab_cycle_shortcut(&cmd_tab));
            assert_eq!(PRIMARY_MOD_LABEL, "Ctrl+");
        }
    }
}
