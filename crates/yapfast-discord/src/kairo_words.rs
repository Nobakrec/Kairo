//! Kairo's Keyword alerts: words that notify like a mention when someone
//! else's message has them, wherever it was sent. Settings > Kairo keeps
//! them, comma-separated; the tracker asks [`hits`] as a message comes.

use std::sync::RwLock;

/// The words, lowercased, none empty.
static WORDS: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Sets the words from a comma-separated list.
pub fn set(list: &str) {
    let words = list
        .split(',')
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    *WORDS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = words;
}

/// Whether `content` has one of the words, whatever its case, standing as
/// a word of its own: "cat" is in "my cat!" but not in "category".
pub fn hits(content: &str) -> bool {
    let words = WORDS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if words.is_empty() || content.is_empty() {
        return false;
    }
    let content = content.to_lowercase();
    words.iter().any(|word| stands_in(&content, word))
}

fn stands_in(content: &str, word: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    content.match_indices(word).any(|(at, _)| {
        edge(content[..at].chars().next_back()) && edge(content[at + word.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_word_hits_on_its_own_in_any_case() {
        super::set(" Kairo , cat,,");
        assert!(super::hits("is KAIRO out yet?"));
        assert!(super::hits("my cat!"));
        assert!(!super::hits("a category"));
        assert!(!super::hits(""));
        super::set("");
        assert!(!super::hits("kairo"));
    }
}
