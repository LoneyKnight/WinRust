//! Search untoned pinyin and initials without generating every spelling of a polyphonic name.
use pinyin::ToPinyinMulti;

/// Optional extension of the rust-search pipe. Old servers return an empty
/// result for the reserved control character, so clients can retry literally.
pub const PREFIX: char = '\u{3}';
pub const ACK: &str = "\u{3}ok\n";

/// Fallback after the literal name check. Wildcards stay with the normal filename matcher.
pub fn matches(name: &str, lower_query: &str) -> bool {
    search(name, lower_query, false)
}

/// A file-list type-ahead match must start at the first character of the displayed name.
pub fn starts_with(name: &str, lower_query: &str) -> bool {
    search(name, lower_query, true)
}

fn search(name: &str, q: &str, prefix: bool) -> bool {
    if name.is_ascii() || !q.is_ascii() || !q.bytes().any(|b| b.is_ascii_alphabetic()) || q.contains(['*', '?']) {
        return false;
    }
    scan(name, q.as_bytes(), prefix, false) || scan(name, q.as_bytes(), prefix, true)
}

/// A state records the number of matching query bytes and whether they include a Han character.
/// Merge equal states after each character so even long runs of alternate readings stay bounded.
fn scan(name: &str, query: &[u8], prefix: bool, initials: bool) -> bool {
    let mut active = Vec::<(usize, bool)>::new();
    let mut next = Vec::new();
    for (i, c) in name.chars().enumerate() {
        if prefix && i > 0 && active.is_empty() { return false; }
        next.clear();
        let mut advance = |text: &[u8], han: bool| {
            // A new substring may start partway through a syllable, e.g. "ixin" in "weixin".
            let count = if prefix { usize::from(i == 0) } else { text.len() };
            let starts = (0..count).map(|j| (0, false, &text[j..]));
            let ongoing = active.iter().map(|&(at, seen)| (at, seen, text));
            for (at, seen, part) in ongoing.chain(starts) {
                let rest = &query[at..];
                let n = part.len().min(rest.len());
                if !part[..n].eq_ignore_ascii_case(&rest[..n]) { continue; }
                if n == rest.len() {
                    if seen || han { return true; }
                } else {
                    next.push((at + n, seen || han));
                }
            }
            false
        };
        if c.is_ascii() {
            // Allow "wpswz" as well as "wps wz" for "WPS 文字". Keep the extension separator.
            if matches!(c, ' ' | '_' | '-') && !query.contains(&(c as u8)) { continue; }
            if advance(&[c as u8], false) { return true; }
        } else if let Some(readings) = c.to_pinyin_multi() {
            for reading in readings {
                let bytes = reading.plain().as_bytes();
                if bytes.is_empty() { continue; }
                if advance(if initials { &bytes[..1] } else { bytes }, true) { return true; }
            }
        }
        next.sort_unstable();
        next.dedup();
        std::mem::swap(&mut active, &mut next);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{matches, starts_with};

    #[test]
    fn type_ahead_only_matches_the_beginning() {
        for q in ["zhushen", "zs", "ZhuSh"] {
            assert!(starts_with("诸神1", q));
            assert!(matches("项目-诸神1", q));
            assert!(!starts_with("项目-诸神1", q));
        }
        assert!(!starts_with("诸神", "hushen"));
        for q in ["130jzph", "130jizaipingheng", "130JZPH.xlsx"] {
            assert!(starts_with("130级再平衡.xlsx", q), "{q}");
        }
        assert!(matches("130级再平衡.xlsx", "zph"));
        assert!(!starts_with("130级再平衡.xlsx", "zph"));
    }

    #[test]
    fn pinyin_and_initial_substrings_keep_ascii_and_extensions() {
        for q in ["weixin", "WX", "ixin", "wx2", "weixin2.pdf", "wpswx", "wps wx"] {
            assert!(matches("我的 WPS 微信2.PDF", q), "{q}");
        }
        assert!(matches("Project-V_规划", "projectvgh"));
        assert!(!matches("微信2.PDF", "wxpdf"));
    }

    #[test]
    fn alternate_readings_do_not_multiply_whole_names() {
        for q in ["qqyinyue", "qqyinle", "qqyy", "qqyl"] { assert!(matches("QQ音乐", q), "{q}"); }
        assert!(matches("重庆银行", "chongqingyinhang"));
        assert!(matches("重庆银行", "cqyh"));
        assert!(matches(&"重".repeat(80), &"cz".repeat(40)));
        assert!(!matches(&"重".repeat(80), &"cx".repeat(40)));
    }

    #[test]
    fn fallback_requires_pinyin_and_a_plain_query() {
        for q in ["", "123", "文", "*.txt", "w?", "zzzzz"] { assert!(!matches("文档123.txt", q)); }
        assert!(!matches("Work-Backup", "workbackup"));
        assert!(!matches("作品 Work-Backup", "workbackup"));
        assert!(!matches("Москва", "moskva"));
    }
}
