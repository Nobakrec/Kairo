//! Kairo's Translate: a message's menu row that shows the message in this
//! computer's language under its text, and hides it again. Google
//! Translate's free web endpoint does the work, as Vencord's Translate
//! does; only the message's text is sent, when the person asks. The
//! translations shown are held for this run only.

use std::{cell::RefCell, collections::HashMap};

use iced::Task;

use crate::app::{App, Message};

/// The longest text sent, in characters.
const MOST: usize = 4000;

/// A message's translation as it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Waiting,
    /// The translation, and the language Google found it was in.
    Done {
        text: String,
        from: String,
    },
    Failed(String),
}

thread_local! {
    static SHOWN: RefCell<HashMap<String, Shown>> = RefCell::new(HashMap::new());
}

/// A message's translation, while it shows.
pub fn shown(item: &str) -> Option<Shown> {
    SHOWN.with(|shown| shown.borrow().get(item).cloned())
}

/// Whether a message's translation shows, for its menu's row.
pub fn showing(item: &str) -> bool {
    SHOWN.with(|shown| shown.borrow().contains_key(item))
}

/// Shows `item`'s translation, asking for it, or hides it.
pub fn toggle(app: &App, item: String, text: String) -> Task<Message> {
    let hidden = SHOWN.with(|shown| shown.borrow_mut().remove(&item).is_some());
    if hidden || text.trim().is_empty() {
        return Task::none();
    }
    SHOWN.with(|shown| shown.borrow_mut().insert(item.clone(), Shown::Waiting));
    let runtime = app.client.shared_runtime();
    let target = language();
    Task::future(async move {
        let result = runtime
            .spawn(fetch(text, target))
            .await
            .unwrap_or_else(|_| Err("Kairo stopped before it could translate.".to_owned()));
        Message::Translated(item, result)
    })
}

/// Keeps what came back for `item`, if its translation still shows.
pub fn arrived(item: String, result: Result<(String, String), String>) {
    SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        if let Some(entry) = shown.get_mut(&item) {
            *entry = match result {
                Ok((text, from)) => Shown::Done { text, from },
                Err(error) => Shown::Failed(error),
            };
        }
    });
}

/// This computer's language, as Google names it: `en`, `es`, `pt-BR`.
fn language() -> String {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "en".to_owned());
    let mut parts = locale.split(['-', '_']);
    let language = parts.next().unwrap_or("en").to_ascii_lowercase();
    match (language.as_str(), parts.next()) {
        ("zh", Some("TW" | "HK" | "Hant")) => "zh-TW".to_owned(),
        ("pt", Some("PT")) => "pt-PT".to_owned(),
        _ => language,
    }
}

async fn fetch(text: String, target: String) -> Result<(String, String), String> {
    let text: String = text.chars().take(MOST).collect();
    let url = reqwest::Url::parse_with_params(
        "https://translate.googleapis.com/translate_a/single",
        &[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target.as_str()),
            ("dt", "t"),
            ("q", text.as_str()),
        ],
    )
    .map_err(|_| "Kairo couldn't ask for this translation.".to_owned())?;
    let failed = |_| "Google Translate couldn't be reached. Try again.".to_owned();
    let response = crate::theme_remote::client()?
        .get(url)
        .send()
        .await
        .map_err(failed)?;
    if !response.status().is_success() {
        return Err(format!(
            "Google Translate said no ({}). Try again later.",
            response.status().as_u16()
        ));
    }
    let bytes = response.bytes().await.map_err(failed)?;
    read(&bytes).ok_or_else(|| "Google Translate's answer didn't read.".to_owned())
}

/// Google's answer, `[[["translated", "original", ...], ...], null, "es", ...]`:
/// the translated pieces joined, and the language it found.
fn read(bytes: &[u8]) -> Option<(String, String)> {
    let answer: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let text: String = answer
        .get(0)?
        .as_array()?
        .iter()
        .filter_map(|piece| piece.get(0)?.as_str())
        .collect();
    let from = answer.get(2).and_then(|from| from.as_str()).unwrap_or("?");
    (!text.is_empty()).then(|| (text, from.to_owned()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_googles_answer() {
        let answer = br#"[[["Hello ","Hola ",null,null,10],["friend","amigo",null,null,10]],null,"es",null]"#;
        assert_eq!(
            super::read(answer),
            Some(("Hello friend".to_owned(), "es".to_owned()))
        );
        assert_eq!(super::read(b"[]"), None);
    }
}
