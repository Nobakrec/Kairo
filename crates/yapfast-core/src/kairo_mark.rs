//! Kairo's badge: how people using Kairo recognise each other, with no
//! server of Kairo's own. Two ways, both opt-in for the person shown:
//!
//! - The mark: a few invisible characters at the end of their About Me,
//!   added and taken away by Settings → Kairo's Kairo badge. Discord shows
//!   nothing different; Kairo shows a Kairo badge on their profile and
//!   never shows the characters.
//! - The list: `kairo-badges.json` in Kairo's own repository, read once a
//!   start, naming people by Discord id with badges of their own ("Kairo
//!   Developer"), as Vencord's badges are given.

use std::collections::HashMap;
use std::sync::RwLock;

/// The mark: invisible separator, zero-width space, invisible separator.
/// Nothing a person types, and nothing Discord draws.
pub const MARK: &str = "\u{2063}\u{200b}\u{2063}";

/// Discord's limit on About Me, in characters.
const BIO_LIMIT: usize = crate::application::BIO_LIMIT;

/// What Kairo shows on a profile with the mark and no badge from the list.
pub const BADGE: &str = "Uses Kairo";

/// Where the list is published.
pub const LIST_URL: &str =
    "https://raw.githubusercontent.com/Nobakrec/Kairo/main/kairo-badges.json";

/// The most the list is read to.
pub const MOST_LIST_BYTES: u64 = 256 * 1024;

/// Whether an About Me carries the mark.
pub fn marked(bio: &str) -> bool {
    bio.contains(MARK)
}

/// An About Me without the mark, as it's shown.
pub fn without_mark(bio: &str) -> String {
    bio.replace(MARK, "")
}

/// An About Me with the mark at its end, once; refused when it would make
/// the About Me longer than Discord allows.
pub fn with_mark(bio: &str) -> Result<String, String> {
    let plain = without_mark(bio);
    let marked = format!("{plain}{MARK}");
    if marked.chars().count() > BIO_LIMIT {
        return Err(format!(
            "Your About Me needs {} free characters for the Kairo badge; shorten it and try again.",
            MARK.chars().count()
        ));
    }
    Ok(marked)
}

/// The list's badges, by Discord user id, once read.
static LIST: RwLock<Option<HashMap<String, Vec<String>>>> = RwLock::new(None);

/// Reads the list's JSON: `{"users": {"<id>": ["Kairo Developer"]}}`.
/// Anything else in it is ignored; a bad file is no list.
pub fn read_list(bytes: &[u8]) -> Result<HashMap<String, Vec<String>>, String> {
    #[derive(serde::Deserialize)]
    struct List {
        #[serde(default)]
        users: HashMap<String, Vec<String>>,
    }
    let list: List = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    Ok(list
        .users
        .into_iter()
        .filter(|(id, _)| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .map(|(id, badges)| {
            let badges = badges
                .into_iter()
                .map(|badge| badge.trim().chars().take(40).collect::<String>())
                .filter(|badge| !badge.is_empty())
                .take(4)
                .collect();
            (id, badges)
        })
        .collect())
}

/// Keeps the list read at start.
pub fn set_list(list: HashMap<String, Vec<String>>) {
    if let Ok(mut kept) = LIST.write() {
        *kept = Some(list);
    }
}

/// The Kairo badges a profile shows: the list's for `user`, else "Uses
/// Kairo" when their About Me carries the mark.
pub fn badges(user: &str, bio: &str) -> Vec<String> {
    let listed = LIST
        .read()
        .ok()
        .and_then(|list| list.as_ref().and_then(|list| list.get(user).cloned()))
        .unwrap_or_default();
    if !listed.is_empty() {
        return listed;
    }
    if marked(bio) {
        vec![BADGE.to_owned()]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_goes_on_once_comes_off_and_keeps_within_discords_limit() {
        let bio = "hi I'm August";
        let marked = with_mark(bio).unwrap();
        assert!(super::marked(&marked));
        assert_eq!(with_mark(&marked).unwrap(), marked, "once");
        assert_eq!(without_mark(&marked), bio);
        let full = "x".repeat(BIO_LIMIT);
        assert!(with_mark(&full).is_err());
    }

    #[test]
    fn the_list_names_people_by_id_and_the_mark_shows_kairo() {
        let list = read_list(
            br#"{"users": {"123": ["Kairo Developer", " "], "abc": ["Nope"]}, "extra": 1}"#,
        )
        .unwrap();
        assert_eq!(list.len(), 1, "ids are numbers");
        assert_eq!(list["123"], vec!["Kairo Developer".to_owned()]);
        set_list(list);
        assert_eq!(badges("123", ""), vec!["Kairo Developer".to_owned()]);
        assert_eq!(badges("456", &format!("hi{MARK}")), vec![BADGE.to_owned()]);
        assert!(badges("456", "hi").is_empty());
        assert!(read_list(b"not json").is_err());
    }
}
