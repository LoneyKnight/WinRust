//! Sidebar commands. Only the shortcut list is edited, never a file at the destination.
use super::*;
use pins::groups::{self, Change, Group, Link};
use group_input::prompt;
pub(super) mod labels;

pub(super) fn apply(h: HWND, change: Change) -> bool {
    match groups::apply(change) {
        Ok(()) => { notify_pins(h); true }
        Err(e) => {
            ui::nav_refresh_pins();
            match e.kind() {
                std::io::ErrorKind::AlreadyExists => warn(h, labels::duplicate()),
                std::io::ErrorKind::InvalidInput => warn(h, labels::invalid()),
                _ => warn(h, &format!("{}\n{e}", labels::save_error())),
            }
            false
        }
    }
}

pub(super) fn create(h: HWND, paths: &[PathBuf]) {
    if let Some(name) = prompt(h, labels::new_group(), "") {
        let change = if paths.is_empty() { Change::Create(name) } else { Change::CreateWith(name, paths.to_vec()) };
        if apply(h, change) { ui::reveal_last_group(); }
    }
}

pub(super) fn add_to_menu(h: HWND, paths: &[PathBuf], at: Option<POINT>) {
    let groups = match groups::load() {
        Ok(groups) => groups,
        Err(e) => return warn(h, &format!("{}\n{e}", labels::save_error())),
    };
    if groups.is_empty() { return create(h, paths); }
    let id = unsafe {
        let m = CreatePopupMenu();
        for (i, g) in groups.iter().enumerate() {
            menu::item(m, i + 2, "\u{E8B7}", &g.name, false);
        }
        menu::sep(m);
        menu::item(m, 1, "\u{E710}", labels::new_group(), false);
        menu::track_at(h, m, at)
    };
    if id == 1 { create(h, paths); }
    else if let Some(g) = groups.get((id - 2) as usize) {
        apply(h, Change::Add(g.name.clone(), paths.to_vec()));
    }
}

fn choose(h: HWND) -> Option<PathBuf> {
    use windows::Win32::{Foundation::HWND as Owner, System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_PICKFOLDERS, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH}};
    let result = (|| unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        d.Show(Some(Owner(h)))?;
        let path = openwith::take(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?);
        windows::core::Result::Ok(PathBuf::from(path))
    })();
    match result {
        Ok(p) => Some(p),
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult() => None,
        Err(e) => { warn(h, &e.message()); None }
    }
}

pub(super) fn group_menu(h: HWND, group: Group, first: bool, last: bool, add_only: bool, at: POINT) {
    let current = cur_dir();
    let id = unsafe {
        let m = CreatePopupMenu();
        if current.is_absolute() && !in_zip() && !sh::is_portable(&current) {
            let title = format!("{}  ·  {}", labels::add_current(), folder_name(&current));
            menu::item(m, 1, "\u{E710}", &title, false);
        }
        menu::item(m, 2, "\u{E838}", labels::add_folder(), false);
        if !group.links.iter().any(|link| link.path == Path::new(BIN)) {
            menu::item(m, 8, "\u{E74D}", &folder_name(Path::new(BIN)), false);
        }
        if !add_only {
            menu::sep(m);
            menu::item(m, 3, "\u{E8AC}", labels::rename_group(), false);
            if !first { menu::item(m, 4, "\u{E74A}", labels::up(), false); }
            if !last { menu::item(m, 5, "\u{E74B}", labels::down(), false); }
            menu::item(m, 6, "\u{E711}", labels::remove_group(), false);
            menu::sep(m);
            menu::item(m, 7, "\u{E8B7}", labels::new_group(), false);
        }
        menu::track_at(h, m, Some(at))
    };
    let name = group.name;
    let change = match id {
        1 => Some(Change::Add(name, vec![current])),
        2 => choose(h).map(|p| Change::Add(name, vec![p])),
        3 => prompt(h, labels::rename_group(), &name).map(|s| Change::Rename(name, s)),
        4 | 5 => Some(Change::Shift(name, if id == 4 { -1 } else { 1 })),
        6 => {
            let yes = unsafe { MessageBoxW(h, w(labels::confirm_remove()).as_ptr(), w(&name).as_ptr(),
                MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2) == IDYES };
            yes.then_some(Change::Remove(name))
        }
        7 => return create(h, &[]),
        8 => Some(Change::Add(name, vec![BIN.into()])),
        _ => None,
    };
    if let Some(change) = change { apply(h, change); }
}

fn folder_name(path: &Path) -> String {
    if path == Path::new(BIN) {
        return t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", cs: "Koš", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통").into();
    }
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

impl Link {
    pub fn title(&self) -> String {
        if self.label.is_empty() { folder_name(&self.path) } else { self.label.clone() }
    }
}

pub(super) fn open(h: HWND, path: PathBuf, new_tab: bool) {
    if path == Path::new(BIN) { unsafe { activate(h, path, true); } }
    else if unc_server(&path).is_none() && unc_share(&path).is_none() && !path.is_dir() {
        warn(h, &format!("{}\n{}", labels::not_found(), path.display()));
    } else if new_tab { tab_open(path); }
    else {
        let list = ST.with_borrow(|st| st.list);
        unsafe { SetFocus(list); } // close the address/search editor before changing folders
        open_path(h, path);
    }
}

pub(super) fn link_menu(h: HWND, groups: &[Group], g: usize, i: usize, at: POINT) {
    let group = &groups[g];
    let link = &group.links[i];
    let id = unsafe {
        let m = CreatePopupMenu();
        menu::item(m, 1, "\u{E8E5}", open_label(), false);
        if link.path != Path::new(BIN) {
            menu::item(m, 2, "\u{E8A9}", open_tab_label(), false);
            menu::item(m, 3, "\u{E71B}", copy_path_label(), false);
        }
        menu::sep(m);
        menu::item(m, 4, "\u{E8AC}", labels::alias(), false);
        menu::item(m, 5, "\u{E838}", labels::change_target(), false);
        if i > 0 { menu::item(m, 6, "\u{E74A}", labels::up(), false); }
        if i + 1 < group.links.len() { menu::item(m, 7, "\u{E74B}", labels::down(), false); }
        if groups.len() > 1 {
            let sub = CreatePopupMenu();
            for (j, dest) in groups.iter().enumerate() {
                if j != g { menu::item(sub, 10 + j, "\u{E8B7}", &dest.name, false); }
            }
            menu::submenu(m, "\u{E8DE}", labels::move_to(), sub);
        }
        menu::sep(m);
        menu::item(m, 8, "\u{E711}", labels::unlink(), false);
        if link.path.is_absolute() {
            menu::sep(m);
            menu::item(m, 9, "\u{E712}", more_label(), false);
        }
        menu::track_at(h, m, Some(at))
    };
    let (name, path) = (group.name.clone(), link.path.clone());
    let change = match id {
        1 | 2 => return open(h, path, id == 2),
        3 => {
            if let Err(e) = sh::clip_text(h, &path_text(&[path])) { warn(h, &e.message()); }
            return;
        }
        4 => prompt(h, labels::alias(), &link.title()).map(|s| Change::Label(name, path, s)),
        5 => choose(h).map(|p| Change::Retarget(name, path, p)),
        6 | 7 => Some(Change::Move(name.clone(), path, name, if id == 6 { i - 1 } else { i + 1 })),
        8 => Some(Change::Unlink(name, path)),
        9 => {
            match sh::show(h, std::slice::from_ref(&path), &[], Some(at), false) {
                Ok(sh::MenuChoice::Custom(MENU_OPEN)) => open(h, path, false),
                Ok(sh::MenuChoice::Custom(MENU_PROPERTIES)) => properties(&path),
                Ok(sh::MenuChoice::Shell { .. }) => reload(h),
                Err(e) => warn(h, &e.message()),
                _ => {}
            }
            return;
        }
        _ => groups.get((id - 10) as usize).map(|dest| Change::Move(name, path, dest.name.clone(), usize::MAX)),
    };
    if let Some(change) = change { apply(h, change); }
}
