use rustix::fs::{CWD, OFlags, RenameFlags, ResolveFlags, renameat_with};
use std::{
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Error, ErrorKind, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub(crate) struct DocId(pub u64);

#[derive(Default)]
pub(crate) struct Document {
    pub path: Option<PathBuf>,
    pub saved: String,
    pub(super) stamp: Option<Stamp>,
}

#[derive(PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Stamp {
    device: u64,
    inode: u64,
    modified: (i64, i64),
    mode: u32,
    uid: u32,
    gid: u32,
    links: u64,
}

fn inspect(path: &Path) -> io::Result<Stamp> {
    stamp_for(&path.symlink_metadata()?)
}

pub(super) fn stamp_for(m: &fs::Metadata) -> io::Result<Stamp> {
    if !m.is_file() {
        return Err(Error::other("Choose a regular file, not a link or device"));
    }
    Ok(Stamp {
        device: m.dev(),
        inode: m.ino(),
        modified: (m.mtime(), m.mtime_nsec()),
        mode: m.mode(),
        uid: m.uid(),
        gid: m.gid(),
        links: m.nlink(),
    })
}

impl Document {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let stamp = inspect(&path)?;
        let saved = fs::read_to_string(&path).map_err(|e| {
            if e.kind() == ErrorKind::InvalidData {
                Error::new(ErrorKind::InvalidData, "Expected UTF-8 Markdown")
            } else {
                e
            }
        })?;
        if saved.contains('\0') {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Binary or UTF-16 text. Expected UTF-8 Markdown",
            ));
        }
        if inspect(&path)? != stamp {
            return Err(conflict());
        }
        Ok(Self {
            path: Some(path),
            saved,
            stamp: Some(stamp),
        })
    }

    pub fn dirty(&self, text: &str) -> bool {
        self.saved != text
    }

    // Save As to a different path always requires a fresh name.
    pub fn save(&mut self, path: PathBuf, text: &str) -> io::Result<()> {
        let mut installed = false;
        self.install(path, text, |_| Ok(()), File::sync_all, &mut installed)
            .map_err(|e| {
                if installed {
                    e
                } else {
                    Error::new(e.kind(), format!("Target untouched by Runic · {e}"))
                }
            })
    }

    fn install(
        &mut self,
        path: PathBuf,
        text: &str,
        before: impl FnOnce(&Path) -> io::Result<()>,
        sync: impl Fn(&File) -> io::Result<()>,
        installed: &mut bool,
    ) -> io::Result<()> {
        if text.contains('\0') {
            return Err(Error::other("Remove NUL characters before saving"));
        }
        let replacing = self.path.as_ref() == Some(&path);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let dir = File::open(parent)?;
        let mut temp = Temporary::create(parent)?;
        temp.file.write_all(text.as_bytes())?;
        if replacing {
            let stamp = self.stamp.as_ref().ok_or_else(conflict)?;
            if stamp.mode & 0o222 == 0 {
                return Err(Error::new(
                    ErrorKind::PermissionDenied,
                    "Read-only file. Use Save As",
                ));
            }
            if stamp.links != 1 || stamp.mode & 0o7000 != 0 {
                return Err(Error::other(
                    "Hard links or special permissions. Use Save As",
                ));
            }
            if !self.unchanged(&path) {
                return Err(conflict());
            }
            // Atomic replacement depends on directory permissions. Also require
            // permission to write the original, without truncating it.
            OpenOptions::new().write(true).open(&path)?;
            compatible_metadata(&path, &temp.path)?;
            let new = temp.file.metadata()?;
            if (new.uid(), new.gid()) != (stamp.uid, stamp.gid) {
                return Err(Error::other("Cannot preserve ownership. Use Save As"));
            }
            temp.file
                .set_permissions(Permissions::from_mode(stamp.mode & 0o777))?;
        }
        temp.file.sync_all()?;
        let stamp = inspect(&temp.path)?;
        before(&path)?;
        if replacing {
            // Exchange keeps a concurrent writer's version recoverable even
            // if it appeared between the comparison and the rename.
            renameat_with(CWD, &temp.path, CWD, &path, RenameFlags::EXCHANGE)?;
            *installed = true;
            temp.cleanup = false;
            // Preserve the displaced inode until both the exchange and
            // the second comparison have succeeded.
            let retain = |e: Error| {
                Error::other(format!(
                    "Target exchanged. Previous entry retained at {} · {e}",
                    temp.path.display()
                ))
            };
            sync(&dir).map_err(retain)?;
            if !self.unchanged(&temp.path) || inspect(&path).ok().as_ref() != Some(&stamp) {
                return Err(retain(conflict()));
            }
            compatible_metadata(&path, &temp.path).map_err(retain)?;
            fs::remove_file(&temp.path).map_err(retain)?;
        } else {
            renameat_with(CWD, &temp.path, CWD, &path, RenameFlags::NOREPLACE).map_err(|e| {
                if e == rustix::io::Errno::EXIST {
                    Error::new(ErrorKind::AlreadyExists, "File exists. Choose a new name")
                } else {
                    e.into()
                }
            })?;
            *installed = true;
            temp.cleanup = false;
        }
        sync(&dir).map_err(|e|Error::other(format!(
            "Target installed, directory sync failed. Durability uncertain, no displaced copy guaranteed · {e}")))?;
        if inspect(&path).ok().as_ref() != Some(&stamp)
            || !fs::read(&path).is_ok_and(|b| b == text.as_bytes())
        {
            return Err(Error::other(
                "Target installed then changed or became inaccessible. No displaced copy guaranteed",
            ));
        }
        self.path = Some(path);
        self.stamp = Some(stamp);
        text.clone_into(&mut self.saved);
        Ok(())
    }

    pub(super) fn unchanged(&self, path: &Path) -> bool {
        inspect(path).is_ok_and(|s| Some(&s) == self.stamp.as_ref())
            && fs::read(path).is_ok_and(|b| b == self.saved.as_bytes())
    }
}

fn compatible_metadata(a: &Path, b: &Path) -> io::Result<()> {
    fn label(path: &Path) -> io::Result<Option<Vec<u8>>> {
        let mut names = [0u8; 4096];
        let size = rustix::fs::listxattr(path, &mut names[..])?;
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

fn conflict() -> Error {
    Error::other("File changed, moved or inaccessible. Use Save As to keep your edits")
}

pub(super) struct Temporary {
    pub(super) file: File,
    pub(super) path: PathBuf,
    pub(super) cleanup: bool,
}
impl Temporary {
    pub(super) fn create(parent: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..100 {
            let path = parent.join(format!(
                ".runic-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(file) => {
                    return Ok(Self {
                        file,
                        path,
                        cleanup: true,
                    });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(Error::other("Cannot reserve temporary file"))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        if self.cleanup {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn open_regular_path(path: &Path, flags: OFlags) -> io::Result<File> {
    Ok(rustix::fs::openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | flags,
        rustix::fs::Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static COUNT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "runic-test-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn round_trip_and_save_as() {
        let dir = Fixture::new();
        let path = dir.0.join("東京.md");
        let copy = dir.0.join("copy.md");
        let source = "\u{feff}# café  \r\n\t**👩🏽‍💻**\n\r".repeat(5000);
        let mut doc = Document::default();
        assert!(!doc.dirty(""));
        assert!(doc.dirty(&source));
        let start = std::time::Instant::now();
        doc.save(path.clone(), &source).unwrap();
        let write = start.elapsed();
        let mut doc = Document::open(path.clone()).unwrap();
        eprintln!(
            "{} bytes, create {write:?}, open {:?}",
            source.len(),
            start.elapsed() - write
        );
        assert_eq!(doc.saved, source);
        doc.save(path.clone(), &source).unwrap();
        assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
        doc.save(copy.clone(), "new").unwrap();
        assert_eq!(doc.path, Some(copy));
        assert_eq!(fs::read_to_string(path).unwrap(), source);
    }

    #[test]
    fn conflict_and_failure_keep_baseline() {
        let dir = Fixture::new();
        let path = dir.0.join("draft.md");
        assert!(Document::open(path.clone()).is_err());
        for bytes in [[0xff, 0xfe], [b'a', 0]] {
            fs::write(&path, bytes).unwrap();
            assert!(Document::open(path.clone()).is_err());
        }
        fs::write(&path, "before").unwrap();
        let mut doc = Document::open(path.clone()).unwrap();
        fs::write(&path, "others").unwrap();
        assert!(doc.save(path.clone(), "mine").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "others");
        let moved = dir.0.join("moved");
        fs::rename(&path, &moved).unwrap();
        assert!(doc.save(path.clone(), "mine").is_err());
        assert!(!path.exists());
        assert_eq!(
            doc.save(moved, "mine").unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert!(doc.save(dir.0.join("missing/file"), "mine").is_err());
        assert!(doc.dirty("mine"));
        assert_eq!(doc.saved, "before");
        assert_eq!(doc.path, Some(path));
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn permission_and_link_safety() {
        let dir = Fixture::new();
        let path = dir.0.join("private");
        fs::write(&path, "before").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o400)).unwrap();
        let mut doc = Document::open(path.clone()).unwrap();
        assert!(doc.save(path.clone(), "mine").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "before");
        assert!(doc.dirty("mine"));
        fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        let mut doc = Document::open(path.clone()).unwrap();
        doc.save(path.clone(), "mine").unwrap();
        assert_eq!(inspect(&path).unwrap().mode & 0o777, 0o640);
        let link = dir.0.join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(Document::open(link).is_err());
        fs::hard_link(&path, dir.0.join("hard")).unwrap();
        assert!(
            Document::open(path.clone())
                .unwrap()
                .save(path, "x")
                .is_err()
        );
    }

    #[test]
    fn exchange_keeps_racing_writer_and_sync_failure_keeps_baseline() {
        for race in [true, false] {
            let dir = Fixture::new();
            let path = dir.0.join("note");
            fs::write(&path, "base").unwrap();
            let mut doc = Document::open(path.clone()).unwrap();
            let e = doc
                .install(
                    path.clone(),
                    "mine",
                    |p| if race { fs::write(p, "other") } else { Ok(()) },
                    |d| {
                        if race {
                            d.sync_all()
                        } else {
                            Err(Error::other("injected sync failure"))
                        }
                    },
                    &mut false,
                )
                .unwrap_err();
            let retained = fs::read_dir(&dir.0)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| p != &path)
                .unwrap();
            assert!(e.to_string().contains(retained.to_str().unwrap()));
            assert_eq!(
                fs::read_to_string(retained).unwrap(),
                if race { "other" } else { "base" }
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
            assert!(doc.dirty("mine"));
            assert!(doc.save(path, "retry").is_err());
        }
    }

    #[test]
    fn new_install_sync_error_and_metadata_refusal() {
        let dir = Fixture::new();
        let path = dir.0.join("note");
        let mut doc = Document::default();
        let err = doc
            .install(
                path.clone(),
                "mine",
                |_| Ok(()),
                |_| Err(Error::other("sync")),
                &mut false,
            )
            .unwrap_err();
        assert!(err.to_string().contains("installed"));
        assert!(doc.path.is_none() && doc.dirty("mine"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        match rustix::fs::setxattr(&path, "user.runic", b"x", rustix::fs::XattrFlags::empty()) {
            Err(rustix::io::Errno::NOTSUP) => return,
            result => result.unwrap(),
        }
        let mut doc = Document::open(path.clone()).unwrap();
        assert!(doc.save(path.clone(), "changed").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }
}
