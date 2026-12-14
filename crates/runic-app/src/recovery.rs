//! A locked file follows the session through each atomic replacement.
use crate::document::{Document, Stamp, Temporary};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs::{self, DirBuilder, File},
    io::{self, Error, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt},
    },
    path::PathBuf,
};

#[derive(Default)]
pub struct Recovery {
    dir: Option<PathBuf>,
    current: Option<Slot>,
    pub offer: Option<Draft>,
    pub due: Option<f64>,
    limit: Option<f64>,
}

struct Slot {
    path: PathBuf,
    _lock: File,
}

pub struct Draft {
    slot: Slot,
    pub doc: Document,
    pub text: String,
}

fn decode(bytes: &[u8]) -> io::Result<(Document, String)> {
    let invalid = || Error::other("Invalid or incomplete draft");
    let (header, data) = bytes.split_at_checked(8).ok_or_else(invalid)?;
    if &header[..4] != b"RMD1" || header[4..] != crc32fast::hash(data).to_le_bytes() {
        return Err(invalid());
    }
    let (path, stamp, saved, text): (Option<Vec<u8>>, Option<Stamp>, String, String) =
        serde_json::from_slice(data)?;
    let path = path.map(|p| PathBuf::from(std::ffi::OsStr::from_bytes(&p)));
    if path.is_some() != stamp.is_some()
        || path.as_ref().is_some_and(|p| !p.is_absolute())
        || (path.is_none() && !saved.is_empty())
        || saved == text
    {
        return Err(invalid());
    }
    Ok((Document { path, stamp, saved }, text))
}

impl Slot {
    fn remove(&self) -> io::Result<()> {
        if let Err(e) = fs::remove_file(&self.path)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        File::open(self.path.parent().unwrap())?.sync_all()
    }

    fn claim(path: PathBuf) -> io::Result<Option<Draft>> {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
            return Err(Error::other("Unsafe recovery file"));
        }
        let mut file = File::open(&path)?;
        match file.try_lock() {
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(e),
            Ok(()) => (),
        }
        // A writer may have replaced or removed this name before we locked it.
        let inode = file.metadata()?.ino();
        if !path.symlink_metadata().is_ok_and(|m| m.ino() == inode) {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let (doc, text) = decode(&bytes)?;
        Ok(Some(Draft {
            slot: Slot { path, _lock: file },
            doc,
            text,
        }))
    }
}

impl Recovery {
    pub fn start(&mut self) -> io::Result<()> {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::home_dir()
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".local/state"))
            })
            .ok_or_else(|| Error::other("No state directory"))?;
        self.init(base.join("runic/recovery"))
    }

    pub fn init(&mut self, dir: PathBuf) -> io::Result<()> {
        let missing = dir
            .ancestors()
            .take_while(|p| !p.exists())
            .collect::<Vec<_>>();
        DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        for path in missing {
            File::open(path.parent().unwrap())?.sync_all()?;
        }
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 {
            return Err(Error::other("Expected a private recovery directory"));
        }

        self.dir = Some(dir);
        self.scan()
    }

    fn scan(&mut self) -> io::Result<()> {
        let mut bad = None;
        for entry in fs::read_dir(self.dir.as_ref().unwrap())? {
            let path = entry?.path();
            if path.extension().is_none_or(|s| s != "draft") {
                continue;
            }
            match Slot::claim(path.clone()) {
                Ok(Some(draft)) => {
                    self.offer = Some(draft);
                    break;
                }
                Ok(None) => (),
                Err(e) => bad = Some(Error::other(format!("Skipped {} · {e}", path.display()))),
            }
        }
        bad.map_or(Ok(()), Err)
    }

    pub fn schedule(&mut self, now: f64) -> Option<f64> {
        self.dir.as_ref()?;
        let limit = *self.limit.get_or_insert(now + 3.);
        self.due = Some((now + 0.65).min(limit));
        self.due
    }

    fn reset(&mut self) {
        self.due = None;
        self.limit = None;
    }

    pub fn write(&mut self, doc: &Document, text: &str) -> io::Result<()> {
        self.reset();
        if !doc.dirty(text) {
            return self.clear();
        }
        let dir = self
            .dir
            .as_ref()
            .ok_or_else(|| Error::other("Recovery unavailable"))?;
        let path = doc.path.as_ref().map(std::path::absolute).transpose()?;
        let data = serde_json::to_vec(&(
            path.as_ref().map(|p| p.as_os_str().as_bytes()),
            &doc.stamp,
            &doc.saved,
            text,
        ))?;
        // A PID can be reused while a previous draft still exists.
        let mut temp = Temporary::create(dir)?;
        while self.current.is_none() && temp.path.with_extension("draft").try_exists()? {
            temp = Temporary::create(dir)?;
        }
        temp.file.try_lock()?;
        temp.file.write_all(b"RMD1")?;
        temp.file.write_all(&crc32fast::hash(&data).to_le_bytes())?;
        temp.file.write_all(&data)?;
        temp.file.sync_all()?;
        let lock = temp.file.try_clone()?;
        let name = if let Some(slot) = &self.current {
            fs::rename(&temp.path, &slot.path)?;
            slot.path.clone()
        } else {
            let name = temp.path.with_extension("draft");
            renameat_with(CWD, &temp.path, CWD, &name, RenameFlags::NOREPLACE)?;
            name
        };
        temp.cleanup = false;
        self.current = Some(Slot {
            path: name,
            _lock: lock,
        });
        File::open(dir)?.sync_all()
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.reset();
        if let Some(slot) = &self.current {
            slot.remove()?;
        }
        self.current = None;
        Ok(())
    }

    pub fn accept(&mut self) -> Option<(Document, String)> {
        let draft = self.offer.take()?;
        self.current = Some(draft.slot);
        Some((draft.doc, draft.text))
    }

    pub fn reject(&mut self) -> io::Result<()> {
        if let Some(draft) = &self.offer {
            draft.slot.remove()?;
        }
        self.offer = None;
        self.scan()
    }
}
