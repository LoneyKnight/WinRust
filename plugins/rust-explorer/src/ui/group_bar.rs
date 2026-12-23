//! Named groups above the built-in Quick access rows. Drawing, hit tests and insertion
//! marks use the same card geometry, including at fractional DPI and after a fold.
use super::*;
use pins::groups::{self, Group, Change};
use favorites::labels;

const HEADER: i32 = 34;
const ROW: i32 = 26;
const BUTTON: i32 = 26;
const GAP: i32 = 9;
const HINT: usize = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Hit { Title(usize), More(usize), Add(usize), Link(usize, usize), New }

#[derive(Clone, Copy)]
struct Press { hit: Hit, y: i32, moving: bool }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Gap { group: usize, index: usize }

thread_local! {
    static GROUPS: RefCell<Vec<Group>> = const { RefCell::new(Vec::new()) };
    static HOT: Cell<Option<Hit>> = const { Cell::new(None) };
    static PRESSING: Cell<Option<Press>> = const { Cell::new(None) };
    static INSERT: Cell<Option<Gap>> = const { Cell::new(None) };
    static DROP: Cell<Option<usize>> = const { Cell::new(None) };
    static ICONS: std::cell::OnceCell<Icons> = const { std::cell::OnceCell::new() };
}

struct Icons { folder: i32, bin: i32, known: Vec<(PathBuf, i32)> }

impl Icons {
    fn load() -> Self {
        // Only special local folders get a shell lookup, once. Never probe a user's
        // network shortcuts or wake a sleeping external drive while painting.
        let known = KNOWN_FOLDERS.with(|f| f.get_or_init(pins::known_folders).iter()
            .filter(|f| !f.path.to_string_lossy().starts_with(r"\\"))
            .map(|f| (f.path.clone(), own_icon(&w(&f.path.to_string_lossy())))).collect());
        Self { folder: stock_icon(SIID_FOLDER), bin: stock_icon(SIID_RECYCLER), known }
    }

    fn get(&self, path: &Path) -> i32 {
        if path == Path::new(BIN) { return self.bin; }
        self.known.iter().find(|(p, i)| *i >= 0 && p == path).map_or(self.folder, |(_, i)| *i)
    }
}

fn card_height(g: &Group) -> i32 {
    sc(HEADER) + if g.collapsed { 0 } else { g.links.len() as i32 * sc(ROW) + sc(6) }
}

fn cards(groups: &[Group]) -> impl Iterator<Item = (usize, &Group, i32, i32)> {
    groups.iter().enumerate().scan(sc(8) - NAVSCROLL.get(), |y, (i, g)| {
        let (top, bottom) = (*y, *y + card_height(g));
        *y = bottom + sc(GAP);
        Some((i, g, top, bottom))
    })
}

pub(super) fn height() -> i32 {
    GROUPS.with_borrow(|groups| groups.iter().map(|g| card_height(g) + sc(GAP)).sum::<i32>() + sc(HEADER))
}

pub(crate) fn reveal_last_group() {
    let h = nav_window() as HWND;
    if h.is_null() { return; }
    unsafe {
        let mut cr = RECT::default();
        GetClientRect(h, &mut cr);
        if let Some((top, bottom)) = GROUPS.with_borrow(|groups| cards(groups).last().map(|(_, _, t, b)| (t, b))) {
            nav_scroll(h, (bottom + sc(GAP) - cr.bottom).min(top - sc(8)).max(0));
        }
    }
}

pub(super) fn refresh() -> bool {
    let Ok(next) = groups::load() else { return false };
    if GROUPS.with_borrow(|g| *g == next) { return false; }
    GROUPS.set(next);
    if PRESSING.take().is_some() { unsafe { ReleaseCapture(); } }
    INSERT.set(None);
    DROP.set(None);
    if HOT.take().is_some() { unsafe { dismiss_tip(); } }
    true
}

fn hit_at(groups: &[Group], x: i32, y: i32, width: i32) -> Option<Hit> {
    let right = width - sc(12);
    if x < sc(5) || x >= width - sc(6) { return None; }
    let mut new_top = sc(8) - NAVSCROLL.get();
    for (i, g, top, bottom) in cards(groups) {
        new_top = bottom + sc(GAP);
        if y < top { return None; }
        if y >= bottom { continue; }
        let dy = y - top - sc(HEADER);
        if dy < 0 {
            return Some(if x >= right - sc(BUTTON) { Hit::Add(i) }
                else if x >= right - 2 * sc(BUTTON) { Hit::More(i) } else { Hit::Title(i) });
        }
        let row = (dy / sc(ROW)) as usize;
        return (row < g.links.len()).then_some(Hit::Link(i, row));
    }
    (y >= new_top && y < new_top + sc(HEADER)).then_some(Hit::New)
}

unsafe fn hit(h: HWND, x: i32, y: i32) -> Option<Hit> {
    let mut cr = RECT::default();
    GetClientRect(h, &mut cr);
    if y < 0 || y >= cr.bottom || nav_on_grip(h, x) { return None; }
    GROUPS.with_borrow(|gs| hit_at(gs, x, y, cr.right))
}

fn gap_at(groups: &[Group], y: i32) -> Option<Gap> {
    let (group, g, top, _) = cards(groups).find(|&(_, _, t, b)| (t..b).contains(&y))?;
    let dy = y - top - sc(HEADER);
    let index = if dy < 0 { g.links.len() } else { ((dy + sc(ROW) / 2) / sc(ROW)) as usize };
    Some(Gap { group, index: index.min(g.links.len()) })
}

/// Any part of a card accepts folders as bookmarks. In particular a drop over
/// another shortcut must not move the actual files into that directory.
pub(crate) fn nav_group_at(y: i32) -> Option<usize> {
    GROUPS.with_borrow(|groups| gap_at(groups, y).map(|d| d.group))
}

pub(crate) fn nav_group_hot(i: Option<usize>) {
    if DROP.replace(i) != i { nav_dirty(); }
}

pub(crate) fn nav_group_drop(h: HWND, i: usize, paths: Vec<PathBuf>) -> bool {
    let name = GROUPS.with_borrow(|gs| gs.get(i).map(|g| g.name.clone()));
    name.is_some_and(|name| favorites::apply(h, Change::Add(name, paths)))
}

unsafe fn click(h: HWND, part: Hit, context: bool, new_tab: bool, x: i32, y: i32) {
    // Snapshot before opening a modal menu. Another window can reload the list
    // while the menu is open, so the edit is addressed by name and path.
    let groups = GROUPS.with_borrow(Clone::clone);
    let owner = GetParent(h);
    let mut at = POINT { x, y };
    ClientToScreen(h, &mut at);
    match part {
        Hit::New => favorites::create(owner, &[]),
        Hit::Title(g) if !context => { favorites::apply(owner, Change::Toggle(groups[g].name.clone())); }
        Hit::Title(g) | Hit::More(g) | Hit::Add(g) => {
            favorites::group_menu(owner, groups[g].clone(), g == 0, g + 1 == groups.len(), !context && part == Hit::Add(g), at);
        }
        Hit::Link(g, i) if context => favorites::link_menu(owner, &groups, g, i, at),
        Hit::Link(g, i) => favorites::open(owner, groups[g].links[i].path.clone(), new_tab),
    }
}

fn move_link(h: HWND, group: usize, index: usize, gap: Gap) {
    let change = GROUPS.with_borrow(|gs| {
        let from = gs.get(group)?;
        let to = gs.get(gap.group)?;
        let pos = if group == gap.group { pins::drop_place(index, gap.index) } else { gap.index };
        if group == gap.group && pos == index { return None; }
        Some(Change::Move(from.name.clone(), from.links.get(index)?.path.clone(), to.name.clone(), pos))
    });
    if let Some(change) = change { favorites::apply(h, change); }
}

unsafe fn clear_hint(h: HWND) {
    KillTimer(h, HINT);
    if HOT.get().is_some() { dismiss_tip(); }
}

unsafe fn hover(h: HWND, x: i32, y: i32) {
    let part = hit(h, x, y);
    if HOT.get() != part {
        clear_hint(h);
        HOT.set(part);
        if part.is_some() && PRESSING.get().is_none() { SetTimer(h, HINT, TIP_DELAY, None); }
        nav_dirty();
    }
    if let Some(mut press) = PRESSING.get() {
        if matches!(press.hit, Hit::Link(..)) && (press.moving || (press.y - y).abs() >= GetSystemMetrics(SM_CYDRAG)) {
            press.moving = true;
            PRESSING.set(Some(press));
            let gap = part.and_then(|_| GROUPS.with_borrow(|gs| gap_at(gs, y)));
            if INSERT.replace(gap) != gap { nav_dirty(); }
        }
    }
}

unsafe fn hint(h: HWND) {
    KillTimer(h, HINT);
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    ScreenToClient(h, &mut p);
    if GetForegroundWindow() != GetParent(h) || HOT.get() != hit(h, p.x, p.y) { return; }
    let label = GROUPS.with_borrow(|gs| match HOT.get()? {
        Hit::Link(g, i) => {
            let l = gs.get(g)?.links.get(i)?;
            (l.path != Path::new(BIN)).then(|| l.path.display().to_string())
        }
        Hit::Add(_) => Some(labels::add().into()),
        Hit::More(_) => Some(labels::group_options().into()),
        Hit::Title(g) => Some(gs.get(g)?.name.clone()),
        Hit::New => None,
    });
    if let Some(text) = label { show_drag_hint(h, p.x, p.y, &text); }
}

pub(super) unsafe fn handle(h: HWND, m: u32, wp: WPARAM, x: i32, y: i32) -> bool {
    match m {
        WM_TIMER if wp == HINT => { hint(h); return true; }
        WM_CAPTURECHANGED => {
            if PRESSING.take().is_some() { INSERT.set(None); nav_dirty(); }
        }
        WM_MOUSELEAVE | WM_MOUSEWHEEL | winrust_common::touch::WM_GESTURE => {
            clear_hint(h);
            if HOT.take().is_some() { nav_dirty(); }
            INSERT.set(None);
            if m == WM_MOUSEWHEEL && PRESSING.get().is_some() {
                nav_scroll(h, -i32::from((wp >> 16) as u16 as i16) * sc(ROW * 2) / 120);
                let mut p = POINT { x, y };
                ScreenToClient(h, &mut p);
                hover(h, p.x, p.y);
                return true;
            }
        }
        WM_MOUSEMOVE if NAV_DRAG.get().is_none() && NAVDRAG.get().is_none() => {
            hover(h, x, y);
            // Still let the pane track mouse leave and clear its built-in hover.
        }
        WM_LBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP if NAV_DRAG.get().is_none() && NAVDRAG.get().is_none() => {
            clear_hint(h);
            let Some(part) = hit(h, x, y) else { return false };
            if m == WM_LBUTTONDOWN {
                PRESSING.set(Some(Press { hit: part, y, moving: false }));
                SetCapture(h);
            } else if m == WM_RBUTTONUP || matches!(part, Hit::Link(..)) {
                click(h, part, m == WM_RBUTTONUP, m == WM_MBUTTONUP, x, y);
            }
            return true;
        }
        WM_LBUTTONUP => {
            let Some(press) = PRESSING.take() else { return false };
            INSERT.set(None);
            ReleaseCapture();
            nav_dirty();
            let Some(part) = hit(h, x, y) else { return true };
            // The final mouse position can change between WM_MOUSEMOVE and the
            // release (capture, a wheel scroll or a coalesced mouse move).
            if let Hit::Link(g, i) = press.hit {
                if press.moving || (y - press.y).abs() >= GetSystemMetrics(SM_CYDRAG) {
                    if let Some(gap) = GROUPS.with_borrow(|gs| gap_at(gs, y)) {
                        move_link(GetParent(h), g, i, gap);
                    }
                    return true;
                }
            }
            if part == press.hit { click(h, part, false, false, x, y); }
            return true;
        }
        _ => {}
    }
    false
}

fn active(groups: &[Group], cur: &Path) -> Option<(usize, usize)> {
    groups.iter().enumerate().flat_map(|(g, group)| group.links.iter().enumerate()
        .map(move |(i, link)| (g, i, &link.path)))
        .filter(|(_, _, p)| cur.starts_with(Path::new(&p.to_string_lossy().to_lowercase())))
        .max_by_key(|(_, _, p)| p.as_os_str().len()).map(|(g, i, _)| (g, i))
}

pub(super) unsafe fn paint(dc: HDC, cr: RECT, cur: &str, body: HFONT) -> bool {
    if sc(8) + height() <= NAVSCROLL.get() { return false; }
    let heading = font(14, 600, ui_face()) as HFONT;
    let symbols = font(13, 400, winrust_common::style::icon_face()) as HFONT;
    let arrows = font(10, 400, winrust_common::style::icon_face()) as HFONT;
    let old = SelectObject(dc, heading);
    let (left, right) = (sc(8), cr.right - sc(8));
    let hot = HOT.get();
    let p = pal();
    let card = mix(p.bg, p.text, if winrust_common::style::style().light() { 0.045 } else { 0.065 });
    let hover = mix(card, p.text, 0.09);
    let images = small_icons();
    let mut iw = 0;
    let mut ih = 0;
    if images != 0 { ImageList_GetIconSize(images as _, &mut iw, &mut ih); }
    ICONS.with(|v| { v.get_or_init(Icons::load); });
    let selected = GROUPS.with_borrow(|groups| {
        let here = active(groups, Path::new(cur));
        let mut next = sc(8) - NAVSCROLL.get();
        for (g, group, top, bottom) in cards(groups) {
            next = bottom + sc(GAP);
            if bottom <= 0 || top >= cr.bottom { continue; }
            let rows = top + sc(HEADER);
            let target = DROP.get() == Some(g);
            let stripe = INSERT.get().filter(|gap| gap.group == g);
            let in_group = here.is_some_and(|(id, _)| id == g);
            let highlight = target || (group.collapsed && (in_group || stripe.is_some()));
            fill(dc, rc(left, top, right, bottom), if highlight { mix(card, p.accent, 0.19) } else { card }, sc(7));
            let buttons = right - sc(4) - 2 * sc(BUTTON);
            SelectObject(dc, arrows);
            text(dc, if group.collapsed { "\u{E76C}" } else { "\u{E70D}" },
                rc(left + sc(3), top, left + sc(23), rows), if in_group { p.accent } else { p.dim }, DT_CENTER);
            SelectObject(dc, heading);
            let color = if target || hot == Some(Hit::Title(g)) { p.accent } else { p.text };
            text(dc, &group.name, rc(left + sc(25), top, buttons - sc(2), rows), color, DT_LEFT);
            SelectObject(dc, symbols);
            for (x, part, glyph) in [(buttons, Hit::More(g), "\u{E712}"), (buttons + sc(BUTTON), Hit::Add(g), "\u{E710}")] {
                let r = rc(x, top + sc(4), x + sc(BUTTON), rows - sc(4));
                if hot == Some(part) { fill(dc, r, hover, sc(5)); }
                text(dc, glyph, r, if hot == Some(part) { p.accent } else { p.text }, DT_CENTER);
            }
            if group.collapsed { continue; }
            for (i, link) in group.links.iter().enumerate() {
                let y = rows + i as i32 * sc(ROW);
                let end = y + sc(ROW);
                if end <= 0 || y >= cr.bottom { continue; }
                let current = here == Some((g, i));
                if current || hot == Some(Hit::Link(g, i)) {
                    fill(dc, rc(left + sc(4), y, right - sc(4), end), if current { mix(card, p.accent, 0.20) } else { hover }, sc(5));
                }
                if current { fill(dc, rc(left + sc(4), y + sc(5), left + sc(7), end - sc(5)), p.accent, sc(2)); }
                let icon = ICONS.with(|v| v.get().map_or(-1, |icons| icons.get(&link.path)));
                if images != 0 && icon >= 0 {
                    let (ix, iy) = (left + sc(20) - iw / 2, (y + end - ih) / 2);
                    ImageList_Draw(images as _, icon, dc, ix, iy, ILD_TRANSPARENT);
                    svn::paint(dc, &link.path, None, ix, iy, ih);
                } else {
                    SelectObject(dc, symbols);
                    text(dc, "\u{E8B7}", rc(left + sc(8), y, left + sc(32), end), p.dim, DT_CENTER);
                }
                SelectObject(dc, body);
                text(dc, &link.title(), rc(left + sc(34), y, right - sc(10), end), p.text, DT_LEFT);
            }
            if let Some(gap) = stripe {
                let y = rows + gap.index as i32 * sc(ROW);
                fill(dc, rc(left + sc(8), y - sc(1), right - sc(8), y + sc(1)), p.accent, sc(1));
            }
        }
        let end = next + sc(HEADER);
        if hot == Some(Hit::New) { fill(dc, rc(left, next, right, end), hover, sc(6)); }
        SelectObject(dc, symbols);
        text(dc, "\u{E710}", rc(left + sc(8), next, left + sc(32), end), p.accent, DT_CENTER);
        SelectObject(dc, body);
        text(dc, labels::new_group(), rc(left + sc(34), next, right - sc(6), end), p.text, DT_LEFT);
        here.is_some()
    });
    SelectObject(dc, old);
    for f in [heading, symbols, arrows] { DeleteObject(f); }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<Group> {
        let group = |name: &str, dir: &str, collapsed| Group {
            name: name.into(), collapsed,
            links: vec![groups::Link { path: dir.into(), label: "脚本".into() }],
        };
        vec![group("First", r"D:\Game", false), group("Next", r"D:\Game\data", true)]
    }

    #[test]
    fn header_buttons_folds_gaps_and_scroll_use_the_painted_geometry() {
        let groups = fixture();
        let width = sc(232);
        let hit = |x, y| hit_at(&groups, sc(x), sc(y), width);
        assert_eq!(hit(45, 12), Some(Hit::Title(0)));
        assert_eq!(hit(180, 12), Some(Hit::More(0)));
        assert_eq!(hit(198, 12), Some(Hit::Add(0)));
        assert_eq!(hit(24, 43), Some(Hit::Link(0, 0)));
        assert_eq!(hit(24, 79), None);
        assert_eq!(hit(24, 85), Some(Hit::Title(1)));
        assert_eq!(hit(24, 130), Some(Hit::New));
        assert_eq!(gap_at(&groups, sc(48)), Some(Gap { group: 0, index: 0 }));
        assert_eq!(gap_at(&groups, sc(65)), Some(Gap { group: 0, index: 1 }));
        assert_eq!(gap_at(&groups, sc(86)), Some(Gap { group: 1, index: 1 }));
        NAVSCROLL.set(sc(75));
        assert_eq!(hit(24, 12), Some(Hit::Title(1)));
        NAVSCROLL.set(0);
        assert_eq!(hit_at(&[], sc(30), sc(24), width), Some(Hit::New));
    }

    #[test]
    fn folder_drops_cannot_leak_from_a_card_or_new_button_to_quick_access() {
        GROUPS.set(fixture());
        for scroll in [0, sc(40)] {
            NAVSCROLL.set(scroll);
            assert_eq!(nav_group_at(sc(55) - scroll), Some(0));
            assert_eq!(nav_group_at(sc(95) - scroll), Some(1));
            assert!(!nav_pin_zone(sc(55) - scroll));
            assert!(!nav_pin_zone(quick_top() - 1));
            assert_eq!(nav_group_at(quick_top() - 1), None);
            assert!(nav_pin_zone(quick_top()));
        }
        NAVSCROLL.set(0);
        GROUPS.set(vec![]);
    }

    #[test]
    fn active_shortcut_matches_whole_components_and_prefers_the_deepest_match() {
        let groups = fixture();
        assert_eq!(active(&groups, Path::new(r"d:\game\data\textures")), Some((1, 0)));
        assert_eq!(active(&groups, Path::new(r"d:\game\scripts")), Some((0, 0)));
        assert_eq!(active(&groups, Path::new(r"d:\game2")), None);
    }
}
