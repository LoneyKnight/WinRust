use crate::*;

pub(crate) const SHOW: usize = 100;

pub(crate) fn full_path(idx: &Index, drive: char, mut rec: u32) -> String {
    let mut parts = Vec::new();
    // depth cap guards against cycles in a corrupt index
    while let Some((parent, name)) = idx.get(rec) {
        parts.push(name);
        rec = parent;
        if parts.len() > 256 {
            break;
        }
    }
    parts.reverse();
    format!("{drive}:\\{}", parts.join("\\"))
}

/// Case-insensitive `name.contains(t)` for an already-lowercase `t`. Names are scanned millions of times
/// per query, so the ASCII case (nearly all names) must not allocate.
pub(crate) fn contains_ci(name: &str, t: &str) -> bool {
    if name.is_ascii() {
        // Lowercasing an ASCII name cannot introduce a non-ASCII term.
        if !t.is_ascii() { return false; }
        let (h, n) = (name.as_bytes(), t.as_bytes());
        if n.is_empty() {
            return true;
        }
        if n.len() > h.len() {
            return false;
        }
        // hand-rolled: the first-byte test rejects almost every position without a call
        'at: for i in 0..=h.len() - n.len() {
            if h[i].to_ascii_lowercase() != n[0] {
                continue;
            }
            for j in 1..n.len() {
                if h[i + j].to_ascii_lowercase() != n[j] {
                    continue 'at;
                }
            }
            return true;
        }
        false
    } else {
        name.to_lowercase().contains(t)
    }
}

/// A record the user's exclusions hide: its path's names are compared on the way up to the root, no String is built.
pub(crate) fn excluded(idx: &Index, drive: char, mut rec: u32, rules: &[Exclude]) -> bool {
    let mut names = Vec::with_capacity(16);
    while let Some((parent, name)) = idx.get(rec) {
        names.push(name);
        rec = parent;
        if names.len() > 256 {
            break;
        }
    }
    names.reverse();
    rules.iter().any(|r| r.hides(drive, &names))
}

/// A leading `*` anchors a nonempty suffix to the end of the file name; plain terms match anywhere.
pub(crate) fn term_matches(name: &str, t: &str) -> bool {
    match t.strip_prefix('*').filter(|e| !e.is_empty()) {
        Some(e) if !e.is_ascii() => !name.is_ascii() && name.to_lowercase().ends_with(e),
        Some(e) => name.len() >= e.len() && name.as_bytes()[name.len() - e.len()..].eq_ignore_ascii_case(e.as_bytes()),
        None => contains_ci(name, t),
    }
}

/// Ranked paths (exact name, then name starts with first term, then the rest; shorter names first) and total hit count.
/// Paths under `rules` (the user's search-exclude.txt) are not hits at all, so they cannot fill the 100 rows.
pub(crate) fn query(idx: &Index, drive: char, terms: &[String], rules: &[Exclude]) -> (Vec<String>, usize) {
    query_page(idx, drive, terms, rules, 0, false)
}

type Candidate = (u8, u8, u8, usize, u32);
type RankedPath = (u8, u8, u8, u8, usize, String);

/// Rank one fixed-size candidate block at a time. The record number breaks ties, so a stable index
/// gives disjoint pages even when the parallel scan returns the same candidates in a different order.
pub(crate) fn query_page(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], offset: usize, pinyin: bool) -> (Vec<String>, usize) {
    // Use the same match priority before the candidate cut and in the final page order.
    let mut hits: Vec<Candidate> = idx.par_filter_map(|rec, n| {
        let mut phonetic = false;
        for t in terms {
            if term_matches(n, t) { continue; }
            if !pinyin || !pinyin_match::matches(n, t) { return None; }
            phonetic = true;
        }
        if !rules.is_empty() && excluded(idx, drive, rec, rules) { return None; }
        let n = n.to_lowercase(); // only for the few hits
        let stem = strip_app_ext(&n);
        let rank = if stem == terms[0] || n == terms[0] { 0 } else if n.starts_with(&terms[0]) { 1 } else { 2 };
        // A literal prefix still wins, but thousands of incidental "zs" substrings must not bury 诸神.
        // Keep the extra key constant for old clients so their launchable-first order is unchanged.
        let priority = if !phonetic { if pinyin && rank == 2 { 2 } else { 0 } }
            else if rank < 2 || pinyin_match::starts_with(&n, &terms[0]) { 1 }
            else { 3 };
        Some((priority, !is_launchable_ext(&n) as u8, rank, stem.len(), rec))
    });
    let total = hits.len();
    if offset >= total { return (Vec::new(), total); }
    // A common prefix ("zs" for zstd files) can fill thousands of literal
    // results. Share each page between literal and phonetic matches until one
    // runs out. Use cumulative quotas so partial pages never duplicate a hit.
    let end = total.min(offset + SHOW);
    let paths = if pinyin {
        let mut split = 0;
        for i in 0..hits.len() {
            if matches!(hits[i].0, 0 | 2) { // literal prefix or substring
                hits.swap(i, split);
                split += 1;
            }
        }
        let (literal, phonetic) = hits.split_at_mut(split);
        let quota = |n: usize| (n / 2).max(n.saturating_sub(total - split)).min(split);
        let (lo, hi) = (quota(offset), quota(end));
        let mut page = ranked_range(idx, drive, literal, lo, hi);
        page.extend(ranked_range(idx, drive, phonetic, offset - lo, end - hi));
        page.sort_unstable();
        page
    } else {
        ranked_range(idx, drive, &mut hits, offset, end)
    };
    (paths.into_iter().map(|t| t.5).collect(), total)
}

/// Select only the thousand-candidate blocks intersecting this slice. The
/// split between match types need not line up with a block boundary.
fn ranked_range(idx: &Index, drive: char, hits: &mut [Candidate], lo: usize, hi: usize) -> Vec<RankedPath> {
    const CAND: usize = 10 * SHOW;
    let mut out = Vec::with_capacity(hi - lo);
    if lo == hi { return out; }
    for start in (lo / CAND * CAND..hi).step_by(CAND) {
        if start != 0 { hits.select_nth_unstable(start); }
        let block = &mut hits[start..];
        if block.len() > CAND { block.select_nth_unstable(CAND - 1); }
        let mut paths: Vec<RankedPath> = block.iter().take(CAND).copied()
            .map(|(priority, _, rank, _, f)| {
                let p = full_path(idx, drive, f);
                let l = p.to_lowercase();
                let tier = path_tier(&l);
                let junk = JUNK.iter().any(|j| l.contains(j)) as u8;
                (priority, tier, rank, junk, p.len(), p)
            })
            .collect();
        paths.sort_unstable();
        out.extend(paths.into_iter().take(hi - start).skip(lo.saturating_sub(start)));
    }
    out
}

pub(crate) const JUNK: [&str; 2] = ["\\winsxs\\", "\\windowsapps\\"];

pub(crate) fn render(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], pinyin: bool) -> String {
    // A colon cannot occur in a Windows file name. Keep the existing line protocol and exclusions.
    let (offset, terms) = match terms.first().and_then(|t| t.strip_prefix("page:")) {
        Some(n) => {
            let Some(offset) = n.parse::<usize>().ok().and_then(|p| p.checked_sub(1)).and_then(|p| p.checked_mul(SHOW))
                else { return String::new() };
            (offset, &terms[1..])
        }
        None => (0, terms),
    };
    if terms.is_empty() { return String::new(); }
    let (paths, total) = query_page(idx, drive, terms, rules, offset, pinyin);
    let mut out = paths.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    let remaining = total.saturating_sub(offset + paths.len());
    if remaining > 0 {
        out += &format!("... {remaining} more (page:{})\n", offset / SHOW + 2);
    }
    out
}

/// The reply to a content search's request `\u{2}folder\u{2}ext,ext`: every file under the folder with one of those
/// extensions. Names only: the client reads them with its own rights.
pub(crate) fn list_files(idx: &Index, drive: char, request: &str, rules: &[Exclude]) -> String {
    let (folder, exts) = request.split_once(LIST).unwrap_or((request, ""));
    let folder = format!("{}\\", folder.trim_end_matches('\\').to_lowercase());
    let exts: Vec<&str> = exts.split(',').collect();
    let paths = idx.par_filter_map(|rec, n| {
        let (_, ext) = n.rsplit_once('.')?;
        if !exts.iter().any(|e| ext.eq_ignore_ascii_case(e)) || excluded(idx, drive, rec, rules) {
            return None;
        }
        let p = full_path(idx, drive, rec);
        p.to_lowercase().starts_with(&folder).then_some(p)
    });
    format!("{LIST}ok\n{}", paths.join("\n"))
}

