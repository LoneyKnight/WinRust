//! Relative modification times for the file list. Both timestamps are UTC FILETIME ticks.
use super::mix;
use winrust_common::{style::rgb, t, tf};

const SECOND: u64 = 10_000_000;
const MINUTE: u64 = 60 * SECOND;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// Month index and day within that month, both zero-based. Inverse of listing::civil_days
/// with the 400-year cycle starting in March 1600, 306 days before the FILETIME epoch.
fn month_day(ticks: u64) -> (u64, u64) {
    let days = ticks / DAY + 306;
    let cycle = days / 146_097;
    let d = days % 146_097;
    let year = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let in_year = d - (365 * year + year / 4 - year / 100);
    let month = (5 * in_year + 2) / 153;
    ((cycle * 400 + year) * 12 + month, in_year - (153 * month + 2) / 5)
}

/// An anniversary on the 29th, 30th or 31st falls on the last day of a shorter month.
fn months_since(now: u64, modified: u64) -> u64 {
    let (month, day) = month_day(now);
    let (then, old_day) = month_day(modified);
    let incomplete = day < old_day && month_day(now + DAY).0 == month;
    month - then - u64::from(incomplete)
}

/// Compact localized label and COLORREF fill for dark lettering. Allow a small clock
/// difference for a file written just after the current paint pass sampled the time.
pub(super) fn badge(now: u64, modified: u64) -> Option<(String, u32)> {
    if now == 0 || modified == 0 || now.max(modified) > i64::MAX as u64 || modified > now + 5 * SECOND {
        return None;
    }
    let elapsed = now.saturating_sub(modified);
    let orange = rgb(0xff, 0xb6, 0x78);
    let gold = rgb(0xff, 0xda, 0x88);
    if elapsed < MINUTE {
        let text = t!("сейчас", "now", ja: "今", pt: "agora", zh: "刚刚", cs: "teď", es: "ahora",
            de: "jetzt", fr: "à l’instant", tr: "şimdi", tw: "剛剛", ko: "방금");
        return Some((text.into(), orange));
    }
    if elapsed < HOUR {
        let n = elapsed / MINUTE;
        let text = tf!("{} мин", "{} min", ja: "{} 分", pt: "{} min", zh: "{} 分", cs: "{} min", es: "{} min",
            de: "{} Min", fr: "{} min", tr: "{} dk", tw: "{} 分", ko: "{}분", n);
        return Some((text, mix(orange, gold, n as f32 / 60.0)));
    }
    if elapsed < DAY {
        let n = elapsed / HOUR;
        let text = tf!("{} ч", "{} h", ja: "{} 時間", pt: "{} h", zh: "{} 时", cs: "{} h", es: "{} h",
            de: "{} Std", fr: "{} h", tr: "{} sa", tw: "{} 時", ko: "{}시간", n);
        return Some((text, mix(gold, rgb(0xff, 0xed, 0xa4), n as f32 / 24.0)));
    }
    let days = elapsed / DAY;
    let months = if days < 58 { 0 } else { months_since(now, modified) };
    if months < 2 {
        let text = tf!("{} д", "{} d", ja: "{} 日", pt: "{} d", zh: "{} 天", cs: "{} d", es: "{} d",
            de: "{} T", fr: "{} j", tr: "{} g", tw: "{} 天", ko: "{}일", days);
        let age = (days - 1).min(56) as f32 / 56.0;
        return Some((text, mix(rgb(0xb7, 0xf4, 0xc7), rgb(0x99, 0xef, 0xf2), age)));
    }
    if months < 12 {
        let text = tf!("{} мес", "{} mo", ja: "{} か月", pt: "{} m", zh: "{} 月", cs: "{} měs", es: "{} m",
            de: "{} Mon", fr: "{} mois", tr: "{} ay", tw: "{} 月", ko: "{}개월", months);
        let blue = rgb(0x9c, 0xd5, 0xf3);
        let indigo = rgb(0xa3, 0xb5, 0xf6);
        let fill = match months {
            2 => rgb(0x9e, 0xe3, 0xf4),
            3..=5 => mix(blue, indigo, (months - 3) as f32 / 3.0),
            _ => mix(indigo, rgb(0xd7, 0xce, 0xf8), (months - 6) as f32 / 5.0),
        };
        return Some((text, fill));
    }
    let years = months / 12;
    let text = tf!("{} г", "{} y", ja: "{} 年", pt: "{} a", zh: "{} 年", cs: "{} r", es: "{} a",
        de: "{} J", fr: "{} a", tr: "{} yıl", tw: "{} 年", ko: "{}년", years);
    Some((text, if years == 1 { rgb(0xe5, 0xdb, 0xf7) } else { rgb(0xe8, 0xdc, 0xf5) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = (134_774 + 20_454 + 355) * DAY; // 2026-12-22 UTC

    #[test]
    fn invalid_filetimes_and_clock_skew() {
        for time in [0, NOW + 6 * SECOND, u64::MAX] {
            assert_eq!(badge(NOW, time), None);
        }
        assert_eq!(badge(u64::MAX, NOW), None);
        assert_eq!(badge(NOW, NOW + 5 * SECOND), badge(NOW, NOW));
        assert_eq!(badge(NOW, NOW), Some(("сейчас".into(), 0x78b6ff)));
    }

    #[test]
    fn relative_labels_use_completed_units() {
        for (age, label) in [
            (MINUTE - 1, "сейчас"), (MINUTE, "1 мин"), (HOUR - 1, "59 мин"),
            (HOUR, "1 ч"), (DAY - 1, "23 ч"), (DAY, "1 д"), (60 * DAY, "60 д"),
        ] {
            assert_eq!(badge(NOW, NOW - age).unwrap().0, label);
        }
    }

    #[test]
    fn calendar_months_and_years_use_the_reference_colors() {
        for (days, label, fill) in [
            (57, "57 д", 0xf2ef99), (61, "2 мес", 0xf4e39e), (84, "2 мес", 0xf4e39e),
            (91, "3 мес", 0xf3d59c), (201, "6 мес", 0xf6b5a3), (342, "11 мес", 0xf8ced7),
            (365, "1 г", 0xf7dbe5), (730, "2 г", 0xf5dce8),
        ] {
            assert_eq!(badge(NOW, NOW - days * DAY), Some((label.into(), fill)));
        }
        let leap_day = (134_774 + 19_782) * DAY; // 2024-02-29
        assert_eq!(months_since(leap_day + 364 * DAY, leap_day), 11);
        assert_eq!(months_since(leap_day + 365 * DAY, leap_day), 12);
    }
}
