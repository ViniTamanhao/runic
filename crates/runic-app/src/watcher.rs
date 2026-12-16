//! Drain kernel/OS filesystem events on a keyed wake. Never walk the workspace on idle ticks.
use crate::{App, Document, HistoryMode};
use rune::{Tx, WakeKey};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[cfg(target_os = "linux")]
use rustix::{
    fd::OwnedFd,
    fs::inotify::{self, CreateFlags, ReadFlags as R, WatchFlags as W},
    io::Errno,
};
#[cfg(target_os = "linux")]
use std::{collections::HashMap, mem::MaybeUninit, os::unix::ffi::OsStrExt};

#[cfg(target_os = "macos")]
mod fsevents {
    use std::{
        ffi::{CStr, CString, c_char, c_void},
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
        sync::mpsc::{self, Receiver, Sender, TryRecvError},
    };

    pub const FLAG_MUST_SCAN_SUBDIRS: u32 = 0x0000_0001;
    pub const FLAG_USER_DROPPED: u32 = 0x0000_0002;
    pub const FLAG_KERNEL_DROPPED: u32 = 0x0000_0004;
    pub const FLAG_ROOT_CHANGED: u32 = 0x0000_0020;
    pub const FLAG_MOUNT: u32 = 0x0000_0040;
    pub const FLAG_UNMOUNT: u32 = 0x0000_0080;
    pub const FLAG_ITEM_CREATED: u32 = 0x0000_0100;
    pub const FLAG_ITEM_REMOVED: u32 = 0x0000_0200;
    pub const FLAG_ITEM_RENAMED: u32 = 0x0000_0800;
    pub const FLAG_ITEM_IS_DIR: u32 = 0x0002_0000;

    const CREATE_NO_DEFER: u32 = 0x0000_0002;
    const CREATE_WATCH_ROOT: u32 = 0x0000_0004;
    const CREATE_FILE_EVENTS: u32 = 0x0000_0010;
    const EVENT_ID_SINCE_NOW: u64 = 0xFFFF_FFFF_FFFF_FFFF;

    #[repr(C)]
    struct FSEventStreamContext {
        version: isize,
        info: *mut c_void,
        retain: Option<unsafe extern "C" fn(*const c_void) -> *const c_void>,
        release: Option<unsafe extern "C" fn(*const c_void)>,
        copy_description: Option<unsafe extern "C" fn(*const c_void) -> *const c_void>,
    }

    type Callback = unsafe extern "C" fn(
        stream: *const c_void,
        info: *mut c_void,
        num_events: usize,
        event_paths: *mut c_void,
        event_flags: *const u32,
        event_ids: *const u64,
    );

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeArrayCallBacks: c_void;
        fn CFStringCreateWithFileSystemRepresentation(
            alloc: *const c_void,
            buffer: *const c_char,
        ) -> *const c_void;
        fn CFArrayCreate(
            alloc: *const c_void,
            values: *const *const c_void,
            num_values: isize,
            callbacks: *const c_void,
        ) -> *const c_void;
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn FSEventStreamCreate(
            allocator: *const c_void,
            callback: Callback,
            context: *mut FSEventStreamContext,
            paths_to_watch: *const c_void,
            since_when: u64,
            latency: f64,
            flags: u32,
        ) -> *mut c_void;
        fn FSEventStreamSetDispatchQueue(stream: *mut c_void, q: *mut c_void);
        fn FSEventStreamStart(stream: *mut c_void) -> u8;
        fn FSEventStreamStop(stream: *mut c_void);
        fn FSEventStreamInvalidate(stream: *mut c_void);
        fn FSEventStreamRelease(stream: *mut c_void);
    }

    unsafe extern "C" {
        fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> *mut c_void;
        fn dispatch_release(object: *mut c_void);
    }

    unsafe extern "C" fn on_events(
        _stream: *const c_void,
        info: *mut c_void,
        num_events: usize,
        event_paths: *mut c_void,
        event_flags: *const u32,
        _event_ids: *const u64,
    ) {
        if info.is_null() || event_paths.is_null() || event_flags.is_null() {
            return;
        }
        // SAFETY: `info` points to a live `Sender` until after `FSEventStreamInvalidate`.
        let tx = unsafe { &*(info as *const Sender<(PathBuf, u32)>) };
        let paths = event_paths as *const *const c_char;
        for i in 0..num_events {
            // SAFETY: FSEvents guarantees `num_events` valid C path pointers and flags.
            let cpath = unsafe { *paths.add(i) };
            let flags = unsafe { *event_flags.add(i) };
            if cpath.is_null() {
                continue;
            }
            let bytes = unsafe { CStr::from_ptr(cpath) }.to_bytes();
            let path = PathBuf::from(std::ffi::OsStr::from_bytes(bytes));
            let _ = tx.send((path, flags));
        }
    }

    pub struct Stream {
        stream: *mut c_void,
        queue: *mut c_void,
        tx_box: *mut Sender<(PathBuf, u32)>,
        rx: Receiver<(PathBuf, u32)>,
    }

    impl Stream {
        pub fn start(roots: &[PathBuf]) -> Result<Self, String> {
            let mut cf_strings: Vec<*const c_void> = Vec::with_capacity(roots.len());
            for root in roots {
                let Ok(cstr) = CString::new(root.as_os_str().as_bytes()) else {
                    for s in cf_strings {
                        unsafe { CFRelease(s) };
                    }
                    return Err("Path contains NUL byte".into());
                };
                // SAFETY: `cstr` is NUL-terminated.
                let cf = unsafe {
                    CFStringCreateWithFileSystemRepresentation(std::ptr::null(), cstr.as_ptr())
                };
                if cf.is_null() {
                    for s in cf_strings {
                        unsafe { CFRelease(s) };
                    }
                    return Err("Failed to encode watch path for FSEvents".into());
                }
                cf_strings.push(cf);
            }
            // SAFETY: `cf_strings` holds valid CFString pointers for the call duration.
            let cf_array = unsafe {
                CFArrayCreate(
                    std::ptr::null(),
                    cf_strings.as_ptr(),
                    cf_strings.len() as isize,
                    &raw const kCFTypeArrayCallBacks,
                )
            };
            for s in cf_strings {
                unsafe { CFRelease(s) };
            }
            if cf_array.is_null() {
                return Err("Failed to allocate FSEvents watch list".into());
            }

            let (tx, rx) = mpsc::channel();
            let tx_box = Box::into_raw(Box::new(tx));
            let mut ctx = FSEventStreamContext {
                version: 0,
                info: tx_box as *mut c_void,
                retain: None,
                release: None,
                copy_description: None,
            };
            let flags = CREATE_FILE_EVENTS | CREATE_NO_DEFER | CREATE_WATCH_ROOT;
            // SAFETY: `cf_array` is a valid CFArray of CFStrings; `ctx` is copied by FSEvents.
            let stream = unsafe {
                FSEventStreamCreate(
                    std::ptr::null(),
                    on_events,
                    &mut ctx,
                    cf_array,
                    EVENT_ID_SINCE_NOW,
                    0.08,
                    flags,
                )
            };
            unsafe { CFRelease(cf_array) };
            if stream.is_null() {
                unsafe { drop(Box::from_raw(tx_box)) };
                return Err("FSEventStreamCreate failed".into());
            }

            let label = c"md.runic.fsevents";
            // SAFETY: static NUL-terminated C string label; serial queue (NULL attr).
            let queue = unsafe { dispatch_queue_create(label.as_ptr(), std::ptr::null()) };
            if queue.is_null() {
                unsafe {
                    FSEventStreamRelease(stream);
                    drop(Box::from_raw(tx_box));
                }
                return Err("dispatch_queue_create failed".into());
            }
            unsafe { FSEventStreamSetDispatchQueue(stream, queue) };
            if unsafe { FSEventStreamStart(stream) } == 0 {
                unsafe {
                    FSEventStreamInvalidate(stream);
                    FSEventStreamRelease(stream);
                    dispatch_release(queue);
                    drop(Box::from_raw(tx_box));
                }
                return Err("FSEventStreamStart failed".into());
            }
            Ok(Self {
                stream,
                queue,
                tx_box,
                rx,
            })
        }

        pub fn try_recv(&self) -> Result<(PathBuf, u32), TryRecvError> {
            self.rx.try_recv()
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: Stop + Invalidate synchronizes with the dispatch queue before releasing.
            unsafe {
                FSEventStreamStop(self.stream);
                FSEventStreamInvalidate(self.stream);
                FSEventStreamRelease(self.stream);
                dispatch_release(self.queue);
                drop(Box::from_raw(self.tx_box));
            }
        }
    }

    pub fn is_structural(flags: u32) -> bool {
        flags
            & (FLAG_MUST_SCAN_SUBDIRS
                | FLAG_USER_DROPPED
                | FLAG_KERNEL_DROPPED
                | FLAG_ROOT_CHANGED
                | FLAG_MOUNT
                | FLAG_UNMOUNT
                | FLAG_ITEM_CREATED
                | FLAG_ITEM_REMOVED
                | FLAG_ITEM_RENAMED
                | FLAG_ITEM_IS_DIR)
            != 0
    }

    pub fn is_force_rescan(flags: u32) -> bool {
        flags
            & (FLAG_MUST_SCAN_SUBDIRS
                | FLAG_USER_DROPPED
                | FLAG_KERNEL_DROPPED
                | FLAG_ROOT_CHANGED
                | FLAG_MOUNT
                | FLAG_UNMOUNT)
            != 0
    }

    pub fn path_matches_roots(path: &Path, roots: &[PathBuf]) -> bool {
        roots.iter().any(|r| path.starts_with(r))
    }
}

#[derive(Default)]
pub(super) struct Watcher {
    #[cfg(target_os = "linux")]
    fd: Option<OwnedFd>,
    #[cfg(target_os = "linux")]
    dirs: HashMap<i32, PathBuf>,
    #[cfg(target_os = "macos")]
    stream: Option<fsevents::Stream>,
    #[cfg(target_os = "macos")]
    roots: Vec<PathBuf>,
    files: Vec<PathBuf>,
    next: f64,
    pending: Option<f64>,
    structural: bool,
    touched: HashSet<PathBuf>,
    failed: bool,
}

impl Watcher {
    fn is_active(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.fd.is_some()
        }
        #[cfg(target_os = "macos")]
        {
            self.stream.is_some()
        }
    }

    fn stop(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.fd = None;
        }
        #[cfg(target_os = "macos")]
        {
            self.stream = None;
        }
    }

    fn covers_dir(&self, parent: &Path) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.dirs.values().any(|d| d == parent)
        }
        #[cfg(target_os = "macos")]
        {
            fsevents::path_matches_roots(parent, &self.roots)
        }
    }

    #[cfg(target_os = "linux")]
    fn drain(&mut self, now: f64) -> Result<bool, String> {
        let Some(fd) = &self.fd else { return Ok(false) };
        let mut buffer = [MaybeUninit::uninit(); 16384];
        let mut reader = inotify::Reader::new(fd, &mut buffer);
        let mut count = 0;
        loop {
            let event = match reader.next() {
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => continue,
                Err(e) => return Err(e.to_string()),
                Ok(event) => event,
            };
            count += 1;
            let mask = event.events();
            let structural = mask.intersects(
                R::QUEUE_OVERFLOW
                    | R::UNMOUNT
                    | R::IGNORED
                    | R::DELETE_SELF
                    | R::MOVE_SELF
                    | R::ISDIR,
            );
            let path = self
                .dirs
                .get(&event.wd())
                .zip(event.file_name())
                .map(|(dir, name)| dir.join(std::ffi::OsStr::from_bytes(name.to_bytes())));
            let relevant = structural
                || path.is_none_or(|path| {
                    if self.files.contains(&path) {
                        self.touched.insert(path);
                        return true;
                    }
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(crate::workspace::is_supported_markdown)
                });
            if relevant {
                self.structural |= structural
                    || mask.intersects(R::CREATE | R::DELETE | R::MOVED_TO | R::MOVED_FROM);
                self.pending.get_or_insert(now + 0.12);
            }
            if count >= 2048 && reader.is_buffer_empty() {
                break;
            }
        }
        Ok(self.pending.is_some_and(|due| now >= due))
    }

    #[cfg(target_os = "macos")]
    fn drain(&mut self, now: f64) -> Result<bool, String> {
        let Some(stream) = &self.stream else {
            return Ok(false);
        };
        let mut count = 0;
        loop {
            let (path, flags) = match stream.try_recv() {
                Ok(ev) => ev,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err("FSEvents stream disconnected".into());
                }
            };
            count += 1;
            let force_rescan = fsevents::is_force_rescan(flags);
            let structural = fsevents::is_structural(flags);
            let is_open_file = self.files.contains(&path);
            if is_open_file {
                self.touched.insert(path.clone());
            }
            let is_markdown = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(crate::workspace::is_supported_markdown);
            if force_rescan
                || is_open_file
                || is_markdown
                || (flags & fsevents::FLAG_ITEM_IS_DIR) != 0
            {
                self.structural |= structural;
                self.pending.get_or_insert(now + 0.12);
            }
            if count >= 2048 {
                break;
            }
        }
        Ok(self.pending.is_some_and(|due| now >= due))
    }
}

impl App {
    fn watch_files(&self) -> Vec<PathBuf> {
        self.docs
            .iter()
            .filter_map(|d| d.doc.path.clone())
            .collect()
    }
    pub(super) fn reset_watches(&mut self) {
        let files = self.watch_files();
        let mut watcher = Watcher {
            files: files.clone(),
            ..Default::default()
        };

        #[cfg(target_os = "linux")]
        {
            let mut dirs = HashSet::new();
            if let Some(ws) = &self.workspace {
                dirs.extend(ws.directories());
            }
            for file in &files {
                if let Some(parent) = file.parent() {
                    dirs.insert(parent.to_owned());
                }
            }
            if !dirs.is_empty() {
                match inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK) {
                    Ok(fd) => {
                        let mask = W::ONLYDIR
                            | W::DONT_FOLLOW
                            | W::CREATE
                            | W::DELETE
                            | W::MOVE
                            | W::CLOSE_WRITE
                            | W::MODIFY
                            | W::ATTRIB
                            | W::MOVE_SELF
                            | W::DELETE_SELF;
                        for dir in dirs {
                            match inotify::add_watch(&fd, &dir, mask) {
                                Ok(wd) => {
                                    watcher.dirs.insert(wd, dir);
                                }
                                Err(_) => watcher.failed = true,
                            }
                        }
                        watcher.fd = Some(fd);
                    }
                    Err(_) => watcher.failed = true,
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            let mut roots = Vec::new();
            if let Some(ws) = &self.workspace {
                roots.push(ws.root().to_path_buf());
            }
            for file in &files {
                if let Some(parent) = file.parent() {
                    let canonical =
                        std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_owned());
                    if !roots.iter().any(|r| canonical.starts_with(r)) {
                        roots.push(canonical);
                    }
                }
            }
            if !roots.is_empty() {
                match fsevents::Stream::start(&roots) {
                    Ok(stream) => {
                        watcher.stream = Some(stream);
                        watcher.roots = roots;
                    }
                    Err(_) => watcher.failed = true,
                }
            }
        }

        if watcher.failed {
            self.push_error("Some paths cannot be watched · F5 to retry".into());
        }
        // Retain events arriving while a replacement set is installed.
        if self.watcher.drain(0.).is_err() || self.watcher.pending.is_some() {
            watcher.structural = true;
            watcher.pending = Some(0.);
        }
        self.watcher = watcher;
    }
    fn check_external(&mut self, all: bool) {
        for d in &mut self.docs {
            if let Some(p) = &d.doc.path {
                if all || self.watcher.touched.contains(p) {
                    d.external = !d.doc.unchanged(p);
                }
            } else {
                d.external = false;
            }
        }
    }
    pub(super) fn refresh_files(&mut self, tx: &mut Tx) {
        let previous = self.error.take();
        self.refresh_workspace();
        if self.error.is_none() {
            self.error = previous;
        }
        self.reset_watches();
        self.check_external(true);
        self.invalidate_search(tx);
    }
    pub(super) fn poll_files(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if !self
            .docs
            .iter()
            .filter_map(|d| d.doc.path.as_ref())
            .eq(&self.watcher.files)
        {
            let files = self.watch_files();
            // Opening another file in a watched workspace needs no new descriptor.
            if let Some(ws) = &self.workspace
                && self.watcher.files.iter().chain(&files).all(|p| {
                    p.parent().is_some_and(|parent| {
                        self.watcher.covers_dir(parent) && ws.contains_path(parent)
                    })
                })
            {
                self.watcher.files = files;
            } else {
                self.reset_watches();
                self.check_external(true);
            }
            changed = true;
        }
        if !self.watcher.is_active() || now < self.watcher.next {
            return changed;
        }
        match self.watcher.drain(now) {
            Ok(true) => {
                self.watcher.pending = None;
                if self.watcher.structural {
                    self.refresh_files(tx);
                } else {
                    self.check_external(false);
                    self.watcher.touched.clear();
                    self.invalidate_search(tx);
                }
                changed = true;
            }
            Err(e) => {
                self.watcher.stop();
                self.push_error(format!("Watcher stopped · {e} · F5 to retry"));
                return true;
            }
            Ok(false) => (),
        }
        self.watcher.next = now + 0.15;
        tx.wake_at_key(WakeKey::new(4), self.watcher.next);
        changed
    }
    pub(super) fn reload_external(&mut self, tx: &mut Tx) {
        if self.pending.is_some() || self.picking {
            return;
        }
        let Some(open) = self.active_doc_mut() else {
            return;
        };
        if !open.external || open.dirty() || open.editor.is_composing() {
            return;
        }
        let Some(path) = open.doc.path.clone() else {
            return;
        };
        match Document::reopen(path, u64::MAX) {
            Err(e) => self.error = Some(format!("Cannot reload · {e} · Buffer retained")),
            Ok(doc) => {
                let sel = open.editor.selection();
                let scroll = open.scroll.get();
                open.editor
                    .replace_document(doc.saved.clone(), HistoryMode::Reset);
                open.doc = doc;
                open.external = false;
                open.restore_position(sel.anchor, sel.focus, scroll);
                let (x, y) = open.scroll.get();
                tx.scroll_to_instant_f64("page", x, y);
                self.focus_active(tx);
            }
        }
    }
}
