//! The window one of Discord's games plays in, which is a process of its own:
//! `yapfast --game-window`. A game is a web page and needs a browser engine,
//! which takes a few hundred MB; the process starts with the game and ends
//! with it, so Kairo itself never loads the engine and gets all of that
//! memory back, and a game that crashes takes nothing else down.
//!
//! Kairo starts the process with one [`Job`] as a JSON line on its standard
//! input and [`Control`]s after it, and reads [`Report`]s from its standard
//! output. The process knows nothing of Discord: it shows the game's page in
//! a frame, carries messages both ways, and shows Kairo's questions above it.
//! Kairo answers the page; see `yapfast_discord::games`. A game with a
//! website of its own shows as that website does in a browser instead.

use std::{
    io::{BufRead, Write},
    path::PathBuf,
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(windows)]
mod engine;

/// The argument that starts Kairo as a game's window.
pub const ARGUMENT: &str = "--game-window";

/// Whether games have a window on this system.
pub const SUPPORTED: bool = cfg!(windows);

/// The page the window loads, with the game in a frame. It's in the program,
/// and never comes from the network.
pub const PAGE: &str = include_str!("page.html");

/// The address [`PAGE`] goes by. A game's page only talks with Discord's own
/// site above it, so that's whose address it has here; the window answers it
/// itself, and nothing in it is Discord's.
pub const PAGE_ADDRESS: &str = "https://discord.com/kairo-game";

/// The longest message a game's page may send.
pub const LONGEST: usize = 256 << 10;

/// What [`PAGE`] may load: itself, and the game from `origin` in its frame.
pub fn policy(origin: &str) -> String {
    format!(
        "default-src 'none'; script-src 'nonce-kairo'; style-src 'nonce-kairo'; frame-src {origin}; base-uri 'none'; form-action 'none'"
    )
}

/// The game a window is for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    /// The game's name, which titles the window.
    pub title: String,
    /// Where its page loads from, and the only origin its messages come from.
    pub address: String,
    pub origin: String,
    /// The page is the game's own website, which fills the window in place of
    /// [`PAGE`] and has nothing to say to Kairo. The window stays on it.
    pub site: bool,
    /// What the page is told once it loaded.
    pub parameters: Value,
    /// The game shows on a dark window, as Kairo's theme is.
    pub dark: bool,
    /// The page may open links itself, each of which Kairo is told of.
    pub links: bool,
    /// Where the browser engine keeps the games' files.
    pub folder: PathBuf,
}

/// What Kairo tells a window that's open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    /// Gives the game's page a message.
    Say(Value),
    /// Shows a question above the game.
    Ask {
        id: u64,
        title: String,
        lines: Vec<String>,
        yes: String,
        no: String,
    },
    /// Shows a line for a moment.
    Tell(String),
    /// Has the person pick a picture.
    Pick,
    /// Brings the window forward.
    Front,
    Close,
}

/// What a window tells Kairo. It ends by exiting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Report {
    /// The game's page sent this message.
    Said(Value),
    /// The person answered the question `id`.
    Answered { id: u64, yes: bool },
    /// The person picked a picture, or none.
    Picked(Option<PathBuf>),
    /// The person clicked a link the page opens itself.
    Link(String),
    /// The person copied this address of the game's own website, as it has
    /// them do to invite others.
    Copied(String),
    /// The window can't show games, or no longer.
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// Windows' browser engine, WebView2, isn't installed.
    NoEngine,
    /// The engine didn't start, or stopped.
    Engine,
}

/// Writes a line of Kairo's input. A window whose Kairo is gone has nobody
/// to tell.
fn report(line: &str) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{line}").and_then(|()| output.flush());
}

fn tell(what: &Report) {
    if let Ok(line) = serde_json::to_string(what) {
        report(&line);
    }
}

/// Shows the game Kairo's input names until its window closes, or Kairo is
/// gone.
pub fn run() -> Result<()> {
    let mut input = std::io::stdin().lock().lines();
    let job = input.next().context("no game was given")??;
    let job: Job = serde_json::from_str(&job).context("could not read the game given")?;
    drop(input);
    show(job)
}

#[cfg(windows)]
fn show(job: Job) -> Result<()> {
    engine::show(job)
}

#[cfg(not(windows))]
fn show(_: Job) -> Result<()> {
    tell(&Report::Failed(Failure::NoEngine));
    anyhow::bail!("games have no window on this system")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The page writes its reports as [`Report`] reads them, and Kairo's
    /// controls reach it as [`Control`] writes them.
    #[test]
    fn the_page_and_kairo_write_the_same_messages() {
        let said: Report = serde_json::from_str(r#"{"said":[0,{"v":1}]}"#).unwrap();
        assert_eq!(said, Report::Said(json!([0, {"v": 1}])));
        let answered: Report = serde_json::from_str(r#"{"answered":{"id":3,"yes":true}}"#).unwrap();
        assert_eq!(answered, Report::Answered { id: 3, yes: true });
        assert_eq!(
            serde_json::to_value(Control::Say(json!([1, {}]))).unwrap(),
            json!({"say": [1, {}]})
        );
        assert_eq!(
            serde_json::to_value(Control::Tell("Hi".into())).unwrap(),
            json!({"tell": "Hi"})
        );
        assert_eq!(
            serde_json::to_value(Control::Front).unwrap(),
            json!("front")
        );
        assert_eq!(
            serde_json::to_value(Report::Picked(None)).unwrap(),
            json!({"picked": null})
        );
    }

    #[test]
    fn the_page_loads_nothing_but_the_game() {
        let policy = policy("https://5.discordsays.com");
        assert!(policy.starts_with("default-src 'none';"));
        assert!(policy.contains("frame-src https://5.discordsays.com;"));
        // Its own script and style carry the word the policy asks for.
        assert_eq!(PAGE.matches("nonce=\"kairo\"").count(), 2);
        assert!(!PAGE.contains("innerHTML"));
    }
}
