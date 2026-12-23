//! Ordered sidebar groups. Only the links are edited here, never the folders they point to.
use super::{EditLock, normalize, same_path};
use std::{fs, io::{self, ErrorKind::*, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicUsize, Ordering}};

const HEADER: &str = "# WinRust Folder groups v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group { pub name: String, pub collapsed: bool, pub links: Vec<Link> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link { pub path: PathBuf, pub label: String } // empty label = use the folder name

/// Match the group and link again when saving. Row numbers can change in another window.
pub enum Change {
    Create(String),
    CreateWith(String, Vec<PathBuf>),
    Rename(String, String),
    Remove(String),
    Toggle(String),
    Shift(String, i32),
    Add(String, Vec<PathBuf>),
    Unlink(String, PathBuf),
    Label(String, PathBuf, String),
    Retarget(String, PathBuf, PathBuf),
    Move(String, PathBuf, String, usize), // index in the destination after removing the link
}

fn caption(text: &str) -> io::Result<String> {
    if text.chars().any(char::is_control) { return Err(InvalidInput.into()); }
    Ok(text.trim().to_owned())
}

fn group_name(groups: &[Group], input: &str, except: Option<usize>) -> io::Result<String> {
    let name = caption(input)?;
    if name.is_empty() { return Err(InvalidInput.into()); }
    let key = name.to_lowercase();
    if groups.iter().enumerate().any(|(i, g)| Some(i) != except && g.name.to_lowercase() == key) {
        return Err(AlreadyExists.into());
    }
    Ok(name)
}

fn create(groups: &mut Vec<Group>, input: &str, collapsed: bool, paths: Option<Vec<PathBuf>>) -> io::Result<()> {
    let name = group_name(groups, input, None)?;
    let mut group = Group { name, collapsed, links: Vec::new() };
    if let Some(paths) = paths { group.add_paths(paths)?; }
    groups.push(group);
    Ok(())
}

fn index(groups: &[Group], name: &str) -> io::Result<usize> {
    groups.iter().position(|g| g.name == name).ok_or(NotFound.into())
}

/// No filesystem probes here. A drive or network share can be offline when we read or edit its link.
fn folder(input: &Path) -> io::Result<PathBuf> {
    let text = input.to_str().ok_or(InvalidInput)?;
    if text.eq_ignore_ascii_case(crate::BIN) { return Ok(crate::BIN.into()); }
    let plain = text.strip_prefix(r"\\?\").unwrap_or(text);
    let tail = if plain.as_bytes().get(1) == Some(&b':') { &plain[2..] } else { plain };
    if tail.contains(['*', '?', '"', '<', '>', '|', ':']) || plain.chars().any(char::is_control) {
        return Err(InvalidInput.into());
    }
    normalize(input).ok_or(InvalidInput.into())
}

impl Group {
    fn find(&self, path: &Path) -> Option<usize> {
        self.links.iter().position(|link| same_path(&link.path, path))
    }

    fn locate(&self, path: &Path) -> io::Result<usize> {
        self.find(&folder(path)?).ok_or(NotFound.into())
    }

    fn add(&mut self, path: &Path, label: &str) -> io::Result<()> {
        let path = folder(path)?;
        if self.find(&path).is_some() { return Err(AlreadyExists.into()); }
        self.links.push(Link { path, label: caption(label)? });
        Ok(())
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>) -> io::Result<()> {
        if paths.is_empty() { return Err(InvalidInput.into()); }
        for path in paths { self.add(&path, "")?; }
        self.collapsed = false;
        Ok(())
    }
}

fn edit(groups: &mut Vec<Group>, change: Change) -> io::Result<()> {
    use Change::*;
    match change {
        Create(name) => create(groups, &name, false, None)?,
        CreateWith(name, paths) => create(groups, &name, false, Some(paths))?,
        Rename(name, new) => {
            let i = index(groups, &name)?;
            groups[i].name = group_name(groups, &new, Some(i))?;
        }
        Remove(name) => { groups.remove(index(groups, &name)?); }
        Toggle(name) => {
            let i = index(groups, &name)?;
            groups[i].collapsed = !groups[i].collapsed;
        }
        Shift(name, by) => {
            let i = index(groups, &name)?;
            if !matches!(by, -1 | 1) { return Err(InvalidInput.into()); }
            let to = i.saturating_add_signed(by as isize).min(groups.len() - 1);
            groups.swap(i, to);
        }
        Add(name, paths) => {
            let i = index(groups, &name)?;
            let mut group = groups[i].clone(); // validate the whole drop before making any change
            group.add_paths(paths)?;
            groups[i] = group;
        }
        Unlink(name, path) => {
            let i = index(groups, &name)?;
            let j = groups[i].locate(&path)?;
            groups[i].links.remove(j);
        }
        Label(name, path, label) => {
            let i = index(groups, &name)?;
            let j = groups[i].locate(&path)?;
            groups[i].links[j].label = caption(&label)?;
        }
        Retarget(name, path, new) => {
            let i = index(groups, &name)?;
            let j = groups[i].locate(&path)?;
            let new = folder(&new)?;
            if groups[i].find(&new).is_some_and(|k| k != j) { return Err(AlreadyExists.into()); }
            groups[i].links[j].path = new;
        }
        Move(name, path, target, to) => {
            let (src, dst) = (index(groups, &name)?, index(groups, &target)?);
            let j = groups[src].locate(&path)?;
            if src != dst && groups[dst].find(&groups[src].links[j].path).is_some() {
                return Err(AlreadyExists.into());
            }
            let link = groups[src].links.remove(j);
            let dest = &mut groups[dst];
            dest.links.insert(to.min(dest.links.len()), link);
            dest.collapsed = false;
        }
    }
    Ok(())
}

/// UTF-8, one tab-separated record per line. The label is optional. Unknown records and malformed
/// fields fail the whole read so a later edit cannot silently erase entries we did not understand.
fn decode(text: &str) -> io::Result<Vec<Group>> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some(HEADER) { return Err(InvalidData.into()); }
    let mut groups = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let (kind, value) = line.split_once('\t').ok_or(InvalidData)?;
        match kind {
            "group" | "collapsed" => create(&mut groups, value, kind == "collapsed", None),
            "link" => {
                let (path, label) = value.split_once('\t').unwrap_or((value, ""));
                groups.last_mut().ok_or(InvalidData)?.add(Path::new(path), label)
            }
            _ => return Err(InvalidData.into()),
        }.map_err(|_| InvalidData)?;
    }
    Ok(groups)
}

fn encode(groups: &[Group]) -> String {
    let mut text = format!("{HEADER}\n");
    for g in groups {
        text.push_str(if g.collapsed { "collapsed\t" } else { "group\t" });
        text.push_str(&g.name);
        text.push('\n');
        for link in &g.links {
            text.push_str("link\t");
            text.push_str(&link.path.to_string_lossy());
            if !link.label.is_empty() { text.push('\t'); text.push_str(&link.label); }
            text.push('\n');
        }
    }
    text
}

fn file() -> io::Result<PathBuf> {
    Ok(super::file()?.with_file_name("rust-explorer-groups.txt"))
}

fn read(file: &Path) -> io::Result<Vec<Group>> {
    match fs::read_to_string(file) {
        Ok(text) => decode(&text),
        Err(e) if e.kind() == NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn load() -> io::Result<Vec<Group>> { read(&file()?) }

pub fn apply(change: Change) -> io::Result<()> {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let file = file()?;
    let _guard = EditLock::acquire()?;
    let mut groups = read(&file)?;
    edit(&mut groups, change)?;
    fs::create_dir_all(file.parent().expect("settings directory"))?;
    let tmp = file.with_extension(format!("{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let mut out = fs::File::create_new(&tmp)?;
    let written = out.write_all(encode(&groups).as_bytes());
    drop(out);
    let result = written.and_then(|_| fs::rename(&tmp, &file));
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

#[cfg(test)]
mod tests {
    use super::{*, Change::*};

    fn parse(records: &str) -> Vec<Group> {
        decode(&format!("\u{feff}{HEADER}\r\n{records}")).unwrap()
    }

    #[test]
    fn groups_preserve_order_names_aliases_and_offline_paths() {
        let mut g = parse("group\t工具\r\nlink\tD:\\Example\\Sources\t代码库\r\ncollapsed\t共享\r\nlink\t\\\\server\\share\\资料\r\n");
        edit(&mut g, Create("  新分组  ".into())).unwrap();
        edit(&mut g, Shift("新分组".into(), -1)).unwrap();
        edit(&mut g, Rename("新分组".into(), "游戏".into())).unwrap();
        assert_eq!(g[1].name, "游戏");
        assert!(g[1].links.is_empty() && g[2].collapsed);
        assert_eq!(g[0].links[0].label, "代码库");
        assert_eq!(decode(&encode(&g)).unwrap(), g);
        edit(&mut g, Toggle("共享".into())).unwrap();
        assert!(!g[2].collapsed);
        edit(&mut g, Remove("工具".into())).unwrap();
        assert_eq!(g[0].name, "游戏");
    }

    #[test]
    fn duplicate_checks_are_per_group_and_batches_are_atomic() {
        let mut g = parse("group\tA\nlink\tC:\\One\ncollapsed\tB\n");
        let before = g.clone();
        for change in [Create(" a ".into()), Rename("B".into(), "A".into()),
            Add("A".into(), vec![r"D:\New".into(), "c:/ONE/".into()])] {
            assert_eq!(edit(&mut g, change).unwrap_err().kind(), AlreadyExists);
            assert_eq!(g, before);
        }
        edit(&mut g, Add("B".into(), vec!["c:/one".into()])).unwrap();
        assert!(!g[1].collapsed);
        let change = Move("A".into(), "c:/one".into(), "B".into(), 0);
        assert_eq!(edit(&mut g, change).unwrap_err().kind(), AlreadyExists);
        assert_eq!(g[0].links, before[0].links);
    }

    #[test]
    fn creating_a_group_with_selected_folders_is_atomic() {
        let mut g = Vec::new();
        for paths in [vec![], vec!["C:/ok".into(), "relative".into()], vec!["D:/a".into(), "d:/A".into()]] {
            assert!(edit(&mut g, CreateWith("A".into(), paths)).is_err());
            assert!(g.is_empty());
        }
        edit(&mut g, CreateWith("A".into(), vec!["C:/a".into(), "D:/b".into()])).unwrap();
        assert_eq!(g[0].links.len(), 2);
        assert_eq!(decode(&encode(&g)).unwrap(), g);
    }

    #[test]
    fn moving_and_retargeting_preserve_the_alias() {
        let mut g = parse("group\tA\nlink\tD:\\a\nlink\tD:\\b\nlink\tD:\\c\ncollapsed\tB\n");
        edit(&mut g, Label("A".into(), "d:/A".into(), "文档".into())).unwrap();
        edit(&mut g, Move("A".into(), "D:/a".into(), "A".into(), 2)).unwrap();
        assert_eq!(g[0].links[2].label, "文档");
        let change = Retarget("A".into(), "D:/a".into(), "D:/B".into());
        assert_eq!(edit(&mut g, change).unwrap_err().kind(), AlreadyExists);
        edit(&mut g, Retarget("A".into(), "D:/a".into(), "D:/d".into())).unwrap();
        edit(&mut g, Move("A".into(), "D:/d".into(), "B".into(), usize::MAX)).unwrap();
        assert!(!g[1].collapsed);
        assert_eq!(g[1].links[0].label, "文档");
        let stale = Unlink("A".into(), "D:/d".into());
        assert_eq!(edit(&mut g, stale).unwrap_err().kind(), NotFound);
        edit(&mut g, Unlink("B".into(), "D:/d".into())).unwrap();
        assert!(g[1].links.is_empty());
    }

    #[test]
    fn the_recycle_bin_is_the_only_virtual_link() {
        let mut g = parse("group\t常用\n");
        edit(&mut g, Add("常用".into(), vec![crate::BIN.to_ascii_lowercase().into()])).unwrap();
        assert_eq!(g[0].links[0].path, Path::new(crate::BIN));
        assert_eq!(decode(&encode(&g)).unwrap(), g);
        let other = Retarget("常用".into(), crate::BIN.into(), "::mapdrive".into());
        assert_eq!(edit(&mut g, other).unwrap_err().kind(), InvalidInput);
    }

    #[test]
    fn invalid_edits_and_broken_files_are_rejected() {
        let mut g = parse("group\tA\nlink\tD:\\a\n");
        for change in [Create(" ".into()), Rename("A".into(), "a\nb".into()),
            Label("A".into(), "D:/a".into(), "a\tb".into()), Add("A".into(), vec!["relative".into()])] {
            assert_eq!(edit(&mut g, change).unwrap_err().kind(), InvalidInput);
        }
        assert!(decode("# WinRust Folder groups v2\n").is_err());
        for bad in ["link\tC:\\x", "group\t", "group\tA\ngroup\ta", "group\tA\nlink\trelative",
            "group\tA\nunknown\tfield", "group\tA\nlink\tC:\\x\nlink\tc:/X", "group\tA\nlink\tC:\\x\tb\tc"] {
            assert_eq!(decode(&format!("{HEADER}\n{bad}")).unwrap_err().kind(), InvalidData);
        }
    }
}
