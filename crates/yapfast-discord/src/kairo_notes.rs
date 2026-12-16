//! Kairo's notes next to names: this account's notes on people, all read
//! once as the session starts (`GET /users/@me/notes`) and kept current as
//! notes change, so a name can show its note without asking Discord each
//! time.

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// No more are kept than this; past it, notes come as profiles open.
const MOST: usize = 5000;

static NOTES: RwLock<Option<HashMap<String, Arc<str>>>> = RwLock::new(None);

/// Keeps every note Discord gave, by user id.
pub fn fill(all: &serde_json::Value) {
    let Some(all) = all.as_object() else {
        return;
    };
    let kept = all
        .iter()
        .filter_map(|(user, note)| {
            let note = note.as_str()?.trim();
            (!note.is_empty()).then(|| (user.clone(), Arc::from(note)))
        })
        .take(MOST)
        .collect();
    *NOTES
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(kept);
}

/// Keeps one note as it changes; empty takes it away.
pub fn keep(user: &str, note: &str) {
    let mut notes = NOTES
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let notes = notes.get_or_insert_with(HashMap::new);
    let note = note.trim();
    if note.is_empty() {
        notes.remove(user);
    } else if notes.len() < MOST || notes.contains_key(user) {
        notes.insert(user.to_owned(), Arc::from(note));
    }
}

/// This account's note on `user`, if it has one.
pub fn of(user: &str) -> Option<Arc<str>> {
    NOTES
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()?
        .get(user)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_kept_and_taken_away() {
        fill(&serde_json::json!({"1": "met at the con", "2": "  "}));
        assert_eq!(of("1").as_deref(), Some("met at the con"));
        assert_eq!(of("2"), None);
        keep("3", "plays bass");
        assert_eq!(of("3").as_deref(), Some("plays bass"));
        keep("1", "");
        assert_eq!(of("1"), None);
    }
}
