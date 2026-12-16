//! Kairo's writing tools, applied to what this account sends: Text
//! replacements (a word of the person's swapped for their text) and
//! timestamp tags (`{time 3pm}` sent as a time each reader sees in their
//! own time zone). Settings > Kairo keeps them; [`outgoing`] applies both.

use std::{borrow::Cow, sync::RwLock};

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};

/// The replacements, as typed: what to find and what goes in its place.
static REPLACEMENTS: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());
/// Whether `{time ...}` and `{date ...}` tags become Discord timestamps.
static TIMESTAMPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the replacements from `find=replace` pairs, comma-separated. A
/// pair without `=`, or with nothing to find, is left out.
pub fn set_replacements(list: &str) {
    let pairs = list
        .split(',')
        .filter_map(|pair| {
            let (find, replace) = pair.split_once('=')?;
            let find = find.trim();
            (!find.is_empty()).then(|| (find.to_owned(), replace.trim().to_owned()))
        })
        .collect();
    *REPLACEMENTS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = pairs;
}

/// Turns timestamp tags on or off.
pub fn set_timestamps(on: bool) {
    TIMESTAMPS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `text` as Kairo sends it: its replacements made, then its timestamp
/// tags turned into Discord's. Code (between backticks) stays as typed.
pub fn outgoing(text: &str) -> Cow<'_, str> {
    let replaced = replaced(text);
    if !TIMESTAMPS.load(std::sync::atomic::Ordering::Relaxed) {
        return replaced;
    }
    match with_timestamps(&replaced, Local::now().date_naive()) {
        Cow::Owned(stamped) => Cow::Owned(stamped),
        Cow::Borrowed(_) => replaced,
    }
}

/// `text` with each replacement's word, standing on its own, swapped.
fn replaced(text: &str) -> Cow<'_, str> {
    let pairs = REPLACEMENTS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if pairs.is_empty() || text.contains('`') {
        return Cow::Borrowed(text);
    }
    let mut out = Cow::Borrowed(text);
    for (find, replace) in pairs.iter() {
        let current = out.as_ref();
        let edge = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let mut result = String::new();
        let mut copied = 0;
        for (at, _) in current.match_indices(find.as_str()) {
            if at < copied
                || !edge(current[..at].chars().next_back())
                || !edge(current[at + find.len()..].chars().next())
            {
                continue;
            }
            result.push_str(&current[copied..at]);
            result.push_str(replace);
            copied = at + find.len();
        }
        if copied > 0 {
            result.push_str(&current[copied..]);
            out = Cow::Owned(result);
        }
    }
    out
}

/// `text` with each `{time ...}` and `{date ...}` tag as Discord's
/// timestamp: `{time 3pm}`, `{time 15:30}` or `{time 2026-12-20 3:30pm}`
/// show the time, with the date when one is given; `{date 2026-12-20}`
/// the date. Times are this computer's, on `today` unless a date is
/// given. A tag Kairo can't read stays as typed.
fn with_timestamps(text: &str, today: NaiveDate) -> Cow<'_, str> {
    if !text.contains('{') || text.contains('`') {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut rest = text;
    let mut changed = false;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let tag = &rest[open + 1..open + close];
        out.push_str(&rest[..open]);
        match stamp(tag, today) {
            Some(stamp) => {
                out.push_str(&stamp);
                changed = true;
            }
            None => out.push_str(&rest[open..=open + close]),
        }
        rest = &rest[open + close + 1..];
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// One tag's timestamp, `<t:SECONDS:STYLE>`.
fn stamp(tag: &str, today: NaiveDate) -> Option<String> {
    let (kind, value) = tag.trim().split_once(' ')?;
    let value = value.trim();
    let (date, time) = match value.split_once(' ') {
        Some((date, time)) => (Some(date), Some(time)),
        None if kind.eq_ignore_ascii_case("date") => (Some(value), None),
        None => (None, Some(value)),
    };
    let day = match date {
        Some(date) => NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?,
        None => today,
    };
    let (clock, style) = match (kind.to_ascii_lowercase().as_str(), time) {
        ("time", Some(time)) => (clock(time)?, if date.is_some() { 'f' } else { 't' }),
        ("date", None) => (NaiveTime::MIN, 'D'),
        _ => return None,
    };
    let local = Local.from_local_datetime(&day.and_time(clock)).earliest()?;
    Some(format!("<t:{}:{style}>", local.timestamp()))
}

/// `3pm`, `3:30pm`, `3:30 PM` or `15:30`.
fn clock(time: &str) -> Option<NaiveTime> {
    let time = time.trim().to_ascii_lowercase().replace(' ', "");
    let (digits, pm) = match time.strip_suffix("pm") {
        Some(digits) => (digits.to_owned(), Some(true)),
        None => match time.strip_suffix("am") {
            Some(digits) => (digits.to_owned(), Some(false)),
            None => (time.clone(), None),
        },
    };
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?),
        None => (digits.parse::<u32>().ok()?, 0),
    };
    let hour = match pm {
        Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None => hour,
    };
    NaiveTime::from_hms_opt(hour, minute, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_words_standing_alone() {
        set_replacements("shrug=¯\\_(ツ)_/¯, brb = be right back, nothing");
        assert_eq!(replaced("ok shrug"), "ok ¯\\_(ツ)_/¯");
        assert_eq!(
            replaced("brb, shrugging"),
            "brb, shrugging",
            "not inside words"
        );
        assert_eq!(replaced("brb now"), "be right back now");
        assert_eq!(replaced("`brb`"), "`brb`", "code stays");
        set_replacements("");
        assert_eq!(replaced("brb"), "brb");
    }

    #[test]
    fn tags_become_timestamps_in_local_time() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let at = |h, m| {
            Local
                .from_local_datetime(&day.and_hms_opt(h, m, 0).unwrap())
                .earliest()
                .unwrap()
                .timestamp()
        };
        assert_eq!(
            with_timestamps("meet {time 3:30pm}!", day),
            format!("meet <t:{}:t>!", at(15, 30))
        );
        assert_eq!(
            with_timestamps("{time 2026-12-20 9am} and {date 2026-12-20}", day),
            format!("<t:{}:f> and <t:{}:D>", at(9, 0), at(0, 0))
        );
        assert_eq!(
            with_timestamps("{time 25:00} {hi}", day),
            "{time 25:00} {hi}"
        );
        assert_eq!(clock("12am"), NaiveTime::from_hms_opt(0, 0, 0));
        assert_eq!(clock("12 PM"), NaiveTime::from_hms_opt(12, 0, 0));
    }
}
