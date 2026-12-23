//! TortoiseSVN status is per path, independent of the shared file-type icon.
//! Query the SVN providers directly: the system image list has only 15 overlay
//! slots and may silently omit e.g. Added when other shell extensions are installed.
use super::*;
use std::{collections::{HashMap, HashSet}, sync::{Arc, mpsc}};
use windows::{core::{Interface, PCWSTR}, Win32::{
    System::Com::{CLSIDFromString, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
    UI::Shell::IShellIconOverlayIdentifier,
}};
use windows_sys::Win32::{Graphics::Gdi::HDC, Storage::FileSystem::{GetDriveTypeW, GetFileAttributesW, INVALID_FILE_ATTRIBUTES}, System::Registry::*};

const KEY: &str = r"Software\TortoiseOverlays";
const STATES: &[&str] = &["Normal", "Modified", "Conflict", "Locked", "ReadOnly", "Deleted", "Added", "Ignored", "Unversioned"];

fn reg(root: HKEY, key: &str, name: &str) -> Option<Vec<u16>> {
    let mut buf = vec![0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    let ok = unsafe { RegGetValueW(root, w(key).as_ptr(), w(name).as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
    if ok != 0 || buf[0] == 0 { return None; }
    buf.truncate(bytes as usize / 2);
    Some(buf)
}

#[derive(PartialEq)]
struct Icon { small: isize, large: isize }

impl Drop for Icon {
    fn drop(&mut self) {
        for handle in [self.small, self.large] {
            if handle != 0 { unsafe { DestroyIcon(handle as HICON); } }
        }
    }
}

struct Handler { shell: IShellIconOverlayIdentifier, icon: Arc<Icon> }

impl Handler {
    fn open(state: &str) -> Option<Self> {
        let id = reg(HKEY_LOCAL_MACHINE, &format!(r"{KEY}\{state}"), "SVN")?;
        let name = format!("{state}Icon");
        let file = reg(HKEY_CURRENT_USER, KEY, &name).or_else(|| reg(HKEY_LOCAL_MACHINE, KEY, &name))?;
        unsafe {
            let clsid = CLSIDFromString(PCWSTR(id.as_ptr())).ok()?;
            let shell: IShellIconOverlayIdentifier = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER).ok()?;
            // Tortoise initialises its status provider here. The shared icon theme is in the registry.
            let _ = shell.GetOverlayInfo(&mut [0; 260], &mut 0, &mut 0);
            let load = |size| LoadImageW(ptr::null_mut(), file.as_ptr(), IMAGE_ICON, size, size, LR_LOADFROMFILE) as isize;
            let (small, large) = (load(16), load(32));
            (small != 0 || large != 0).then(|| Self { shell, icon: Arc::new(Icon { small, large }) })
        }
    }

    fn matches(&self, path: PCWSTR, attrs: u32) -> bool {
        // windows-rs maps both S_OK and S_FALSE to Ok(()). Only S_OK means a match.
        unsafe { (self.shell.vtable().IsMemberOf)(self.shell.as_raw(), path, attrs) == windows::Win32::Foundation::S_OK }
    }
}

fn lookup(handlers: &[Handler], path: &Path) -> Option<Arc<Icon>> {
    let drive = drive_of(path)?;
    if unsafe { GetDriveTypeW(w(&format!("{drive}:\\")).as_ptr()) } != 3 { return None; } // fixed local disk
    let wide = w(&path.to_string_lossy());
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES { return None; }
    handlers.iter().find(|h| h.matches(PCWSTR(wide.as_ptr()), attrs)).map(|h| h.icon.clone())
}

type Request = (PathBuf, Option<u32>); // sidebar links survive a folder change
type Reply = (PathBuf, Option<u32>, Option<Arc<Icon>>);

fn worker(hwnd: isize, requests: mpsc::Receiver<Request>, replies: mpsc::Sender<Reply>) {
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
        drop(replies);
        unsafe { PostMessageW(hwnd as HWND, wm::WM_SVN, 0, 0); }
        return;
    }
    let handlers: Vec<_> = STATES.iter().filter_map(|s| Handler::open(s)).collect();
    if !handlers.is_empty() {
        while let Ok(first) = requests.recv() {
            for (path, era) in std::iter::once(first).chain(requests.try_iter().take(31)) {
                let result = if era.is_none_or(|v| wm::LISTING.is_live(v)) { lookup(&handlers, &path) } else { None };
                if replies.send((path, era, result)).is_err() { break; }
            }
            unsafe { PostMessageW(hwnd as HWND, wm::WM_SVN, 0, 0); }
        }
    }
    drop(replies);
    unsafe { PostMessageW(hwnd as HWND, wm::WM_SVN, 0, 0); }
    drop(handlers);
    unsafe { CoUninitialize(); }
}

#[derive(Default)]
struct Entry {
    icon: Option<Arc<Icon>>,
    pending: bool,
    nav: bool,
    row: Option<(u32, usize)>,
    skip: u8,
}

impl Entry {
    fn request(&mut self, tx: &mpsc::SyncSender<Request>, path: &Path) {
        if !self.pending && self.skip == 0 {
            let era = if self.nav { None } else { self.row.map(|(v, _)| v) };
            if era.is_some_and(|v| !wm::LISTING.is_live(v)) { return; }
            self.pending = tx.try_send((path.to_owned(), era)).is_ok();
        }
    }
}

struct Cache {
    entries: HashMap<PathBuf, Entry>,
    tx: mpsc::SyncSender<Request>,
    rx: mpsc::Receiver<Reply>,
}

thread_local! { static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) }; }

pub(super) fn start(h: HWND) {
    let hwnd = h as isize;
    let (tx, requests) = mpsc::sync_channel(192);
    let (replies, rx) = mpsc::channel();
    std::thread::spawn(move || worker(hwnd, requests, replies));
    CACHE.set(Some(Cache { entries: HashMap::new(), tx, rx }));
}

pub(super) fn begin_nav() {
    CACHE.with_borrow_mut(|c| if let Some(c) = c {
        for entry in c.entries.values_mut() { entry.nav = false; }
    });
}

pub(super) fn paint(dc: HDC, path: &Path, row: Option<usize>, x: i32, y: i32, size: i32) {
    if size <= 0 || !path.is_absolute() || drive_of(path).is_none() || is_drive_root(path) { return; }
    let icon = CACHE.with_borrow_mut(|c| {
        let c = c.as_mut()?;
        let e = c.entries.entry(path.to_owned()).or_default();
        if let Some(i) = row { e.row = Some((wm::LISTING.current(), i)); } else { e.nav = true; }
        e.request(&c.tx, path);
        e.icon.clone()
    });
    if let Some(icon) = icon {
        // The .ico is transparent except for its lower-left corner.
        let handle = if icon.large == 0 || (size <= 16 && icon.small != 0) { icon.small } else { icon.large };
        unsafe { DrawIconEx(dc, x, y, handle as HICON, size, size, 0, ptr::null_mut(), DI_NORMAL); }
    }
}

pub(super) fn ready() {
    let (mut nav, mut rows) = (false, Vec::new());
    let mut disabled = false;
    CACHE.with_borrow_mut(|c| if let Some(c) = c {
        loop {
            let (path, era, icon) = match c.rx.try_recv() {
                Ok(reply) => reply,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => { disabled = true; break; }
            };
            let Some(e) = c.entries.get_mut(&path) else { continue };
            e.pending = false;
            if era.is_some_and(|v| !wm::LISTING.is_live(v)) {
                e.request(&c.tx, &path);
                continue;
            }
            e.skip = if icon.is_none() { 5 } else { 1 };
            if e.icon == icon { continue; }
            e.icon = icon;
            nav |= e.nav;
            if let Some((_, i)) = e.row.filter(|&(v, _)| wm::LISTING.is_live(v)) { rows.push(i); }
        }
    });
    if disabled { CACHE.set(None); }
    if nav { ui::nav_dirty(); }
    let list = ST.with_borrow(|st| st.list);
    for i in rows { put(list, LVM_REDRAWITEMS, i, i as isize); }
}

/// The folder timestamp need not change on an edit or commit. Only recheck the
/// current visible paths, and back off outside working copies.
pub(super) fn tick(h: HWND) {
    if unsafe { IsIconic(h) } != 0 || jobs::busy() { return; }
    let list = ST.with_borrow(|st| st.list);
    // SendMessage can cause a synchronous paint. Never keep CACHE borrowed across it.
    let rows: Vec<_> = CACHE.with_borrow(|c| c.iter().flat_map(|c| c.entries.values())
        .filter_map(|e| e.row).filter(|&(era, _)| wm::LISTING.is_live(era)).collect());
    let visible: HashSet<_> = rows.into_iter().filter(|&(_, i)| put(list, LVM_ISITEMVISIBLE, i, 0) != 0).collect();
    CACHE.with_borrow_mut(|c| if let Some(c) = c {
        c.entries.retain(|path, e| {
            e.row = e.row.filter(|row| visible.contains(row));
            if e.row.is_none() && !e.nav { return false; }
            e.skip = e.skip.saturating_sub(1);
            e.request(&c.tx, path);
            true
        });
    });
}
