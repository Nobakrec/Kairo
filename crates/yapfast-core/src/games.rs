//! One of Discord's games played here: its window, a process of its own
//! ([`kairo_game_window`]), and the talk between the page in it and Kairo
//! ([`yapfast_discord::games::bridge`]). A game Discord doesn't have shows
//! its own website there, and has nothing to say. One plays at a time, as in
//! Discord's client. While none does, all of this is a few pointers. See
//! docs/discord/games.md.

use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow};
use kairo_game_window::{Control, Failure, Job, Report};
use tokio::sync::{
    broadcast,
    mpsc::{self, UnboundedReceiver, UnboundedSender},
};
use yapfast_discord::{
    games::{
        self, Game,
        bridge::{Application, Bridge, Do},
    },
    service::{Discord, Live},
};

use crate::{chat::Event, discord};

pub use kairo_game_window::{ARGUMENT, run as show};
pub use yapfast_discord::games::{ALWAYS, Offered, Share, room_link, site};

/// Names another program to show games in, which a test stands in with where
/// games have no window.
const WINDOW: &str = "YAPFAST_GAME_WINDOW";

/// How long a window that was told to close has before it's ended.
const CLOSING: Duration = Duration::from_secs(3);

/// The folder the browser engine keeps the games' files in.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Kairo's theme is dark, so a game's window is.
static DARK: AtomicBool = AtomicBool::new(true);

/// Keeps the games' files in `folder`.
pub fn keep_in(folder: PathBuf) {
    let _ = FOLDER.set(folder);
}

/// Says whether the theme is dark, for the next game's window.
pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// Whether games can be played on this computer.
pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| kairo_game_window::SUPPORTED || std::env::var_os(WINDOW).is_some())
}

/// The game played here, from when Discord says it is to when its window
/// closes. Dropping it closes the window and leaves the game, of which
/// nobody's told: whoever drops it knows.
pub(crate) struct Playing {
    game: String,
    asks: UnboundedSender<Ask>,
}

enum Ask {
    Front,
    /// What the game shared by this id was sent on, or not.
    Shared {
        id: u64,
        sent: bool,
    },
}

impl Playing {
    /// Opens the window of `game`, which this account just joined, and
    /// tells `events` how it goes until it's over.
    pub(crate) fn start(discord: Discord, game: Arc<Game>, events: UnboundedSender<Event>) -> Self {
        let (asks, asked) = mpsc::unbounded_channel();
        let id = game.id.clone();
        tokio::spawn(async move {
            let left = play(&discord, &game, asked, &events).await;
            tracing::info!("a game's window closed");
            // Discord knows already that it ended one.
            let leaves = !matches!(left, Ok(Left::Ended));
            tell_closed(left, &events);
            if leaves && let Err(error) = discord.leave_game(&game).await {
                tracing::debug!(failure = ?yapfast_discord::api::request_failure(&error), "could not leave a game");
            }
        });
        Self { game: id, asks }
    }

    /// Opens the window of a game Discord doesn't have on its own website,
    /// `site`: in the room there that `link` opens, or where one is made. It's
    /// played in `room`, which gets the link to it.
    pub(crate) fn visit(
        application: String,
        site: &'static str,
        room: String,
        link: Option<String>,
        events: UnboundedSender<Event>,
    ) -> Self {
        let (asks, asked) = mpsc::unbounded_channel();
        let id = application.clone();
        tokio::spawn(async move {
            let left = visit(application, site, room, link, asked, &events).await;
            tracing::info!("a game's window closed");
            tell_closed(left, &events);
        });
        Self { game: id, asks }
    }

    pub(crate) fn is(&self, game: &Game) -> bool {
        self.game == game.id
    }

    /// Whether its window closed.
    pub(crate) fn over(&self) -> bool {
        self.asks.is_closed()
    }

    /// Brings its window forward.
    pub(crate) fn front(&self) {
        let _ = self.asks.send(Ask::Front);
    }

    /// Tells the game whether what it shared by `id` was sent on, and goes
    /// back to its window.
    pub(crate) fn shared(&self, id: u64, sent: bool) {
        let _ = self.asks.send(Ask::Shared { id, sent });
    }
}

/// How playing ended.
enum Left {
    /// The person closed the window, or the game did.
    Here,
    /// Kairo closed it: the person left, or plays another.
    Dropped,
    /// Discord ended it, or this account went on to play it elsewhere.
    Ended,
}

/// Says a game's window closed, unless Kairo closed it itself: another's may
/// be open by now.
fn tell_closed(left: Result<Left>, events: &UnboundedSender<Event>) {
    let why = match left {
        Ok(Left::Dropped) => return,
        Ok(Left::Here | Left::Ended) => None,
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "a game ended");
            Some(error.to_string())
        }
    };
    let _ = events.send(Event::GameClosed(why));
}

/// Where the browser engine keeps the games' files.
fn folder() -> PathBuf {
    let known = FOLDER.get().cloned();
    known.unwrap_or_else(|| std::env::temp_dir().join("yapfast-games"))
}

/// What the person is told of a window that failed.
fn failed(failure: Failure) -> anyhow::Error {
    anyhow!(match failure {
        Failure::NoEngine =>
            "Games need Microsoft Edge WebView2, which this computer doesn't have. It's free on microsoft.com.",
        Failure::Engine => "The game's window stopped working. Try again.",
    })
}

/// Shows a game's own website until its window closes, and has the person
/// send on the link to their room there once they copied it.
async fn visit(
    application: String,
    site: &'static str,
    room: String,
    link: Option<String>,
    mut asked: UnboundedReceiver<Ask>,
    events: &UnboundedSender<Event>,
) -> Result<Left> {
    let name = games::name(&application).unwrap_or("Game");
    let (mut window, mut reports) = Window::open(&Job {
        title: name.into(),
        address: link.unwrap_or_else(|| format!("{site}/")),
        origin: site.into(),
        site: true,
        parameters: serde_json::Value::Null,
        dark: DARK.load(Ordering::Relaxed),
        links: false,
        folder: folder(),
    })?;
    tracing::info!(application, "a game's own website opened");
    let _ = events.send(Event::GameOpened {
        room,
        application: application.clone(),
        name: name.into(),
    });
    // The link the person was given to send on, by its number.
    let (mut shares, mut waiting) = (0, None);
    loop {
        tokio::select! {
            report = reports.recv() => match report {
                Some(Report::Copied(link)) if room_link(&link) == Some(&*application) => {
                    if waiting.as_ref().is_some_and(|(_, known)| *known == link) {
                        continue;
                    }
                    shares += 1;
                    waiting = Some((shares, link.clone()));
                    let what = Share::Room(link);
                    let _ = events.send(Event::GameShares { id: shares, what });
                }
                Some(Report::Link(link)) => {
                    let _ = events.send(Event::GameLink(link));
                }
                Some(Report::Failed(failure)) => return Err(failed(failure)),
                Some(_) => {}
                None => return Ok(Left::Here),
            },
            ask = asked.recv() => match ask {
                Some(Ask::Front) => window.front(),
                Some(Ask::Shared { id, .. }) => {
                    if waiting.take_if(|(waits, _)| *waits == id).is_some() {
                        window.front();
                    }
                }
                None => return Ok(Left::Dropped),
            },
        }
    }
}

async fn play(
    discord: &Discord,
    game: &Arc<Game>,
    mut asked: UnboundedReceiver<Ask>,
    events: &UnboundedSender<Event>,
) -> Result<Left> {
    // Listening from the start, so nothing said meanwhile is missed.
    let mut live = discord.live();
    let mut snapshots = discord.snapshots();
    let (application, ticket) = tokio::join!(
        discord.game_application(&game.application),
        discord.game_ticket(&game.application, &game.channel),
    );
    let refused = |error: &anyhow::Error, what: &'static str| {
        tracing::warn!(failure = ?yapfast_discord::api::request_failure(error), what, "a game opens without something of Discord's");
    };
    let application = match application {
        Ok(application) => Application::parse(&game.application, &application),
        Err(error) => {
            refused(&error, "its name");
            Application {
                id: game.application.clone(),
                name: games::name(&game.application).unwrap_or("Game").into(),
                user_install: true,
                links: false,
            }
        }
    };
    // A game loads without one; its own server may then ask more of it.
    let ticket = ticket.inspect_err(|error| refused(error, "a ticket")).ok();
    let frame = uuid::Uuid::new_v4().to_string();
    let parameters = games::parameters(game, ticket.as_deref(), &frame);
    let (mut window, mut reports) = Window::open(&Job {
        title: application.name.clone(),
        address: games::address(&game.application, &parameters),
        origin: games::origin(&game.application),
        site: false,
        parameters,
        dark: DARK.load(Ordering::Relaxed),
        links: application.links,
        folder: folder(),
    })?;
    tracing::info!(
        application = game.application,
        ticket = ticket.is_some(),
        "a game's window opened"
    );
    let _ = events.send(Event::GameOpened {
        room: discord::room_id(
            game.guild.as_deref().unwrap_or(discord::DM_GUILD),
            &game.channel,
        ),
        application: game.application.clone(),
        name: application.name.clone(),
    });
    let (does, mut wanted) = mpsc::unbounded_channel();
    let bridge = Bridge::new(discord.clone(), application, game.clone(), frame, does);
    let left = loop {
        tokio::select! {
            report = reports.recv() => match report {
                Some(Report::Said(message)) => bridge.said(message),
                Some(Report::Answered { id, yes }) => {
                    bridge.answered(id, yes);
                }
                Some(Report::Picked(path)) => bridge.picked(path),
                Some(Report::Link(link)) => {
                    let bridge = bridge.clone();
                    tokio::spawn(async move { bridge.open_link(&link).await });
                }
                Some(Report::Failed(failure)) => {
                    bridge.end();
                    return Err(failed(failure));
                }
                // Only a game's own website copies links.
                Some(Report::Copied(_)) => {}
                None => break Left::Here,
            },
            Some(next) = wanted.recv() => match next {
                Do::Say(message) => window.tell(&Control::Say(message)),
                Do::Ask { id, question } => window.tell(&Control::Ask {
                    id,
                    title: question.title,
                    lines: question.lines,
                    yes: question.yes.into(),
                    no: question.no.into(),
                }),
                Do::Tell(line) => window.tell(&Control::Tell(line.into())),
                Do::Share { id, what } => {
                    window.tell(&Control::Tell("Pick who to send it to in Kairo".into()));
                    let _ = events.send(Event::GameShares { id, what });
                }
                Do::Pick => window.tell(&Control::Pick),
                Do::Open(link) => {
                    let _ = events.send(Event::GameLink(link));
                }
                Do::Close => break Left::Here,
            },
            event = live.recv() => match event {
                Ok(Live::Game { game: now, playing }) if now.id == game.id => {
                    if !playing {
                        break Left::Ended;
                    }
                    bridge.game_changed(now);
                }
                Err(broadcast::error::RecvError::Closed) => break Left::Here,
                _ => {}
            },
            Ok(()) = snapshots.changed() => {
                let snapshot = snapshots.borrow_and_update().clone();
                bridge.voice_changed(&snapshot);
            }
            ask = asked.recv() => match ask {
                Some(Ask::Front) => window.front(),
                // One another took the place of leaves Kairo in front.
                Some(Ask::Shared { id, sent }) => {
                    if bridge.answered(id, sent) {
                        window.front();
                    }
                }
                None => break Left::Dropped,
            },
        }
    };
    bridge.end();
    Ok(left)
}

/// A game's window: Kairo again, as the process that shows it.
struct Window {
    child: Option<Child>,
    input: Option<ChildStdin>,
}

impl Window {
    fn open(job: &Job) -> Result<(Self, UnboundedReceiver<Report>)> {
        let program = match std::env::var_os(WINDOW) {
            Some(program) => PathBuf::from(program),
            None => crate::stream_worker::running_yapfast()?,
        };
        let mut command = Command::new(program);
        command
            .arg(kairo_game_window::ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        crate::logging::configure_worker(&mut command);
        let mut child = command.spawn().context("Kairo couldn't open the game.")?;
        let input = child.stdin.take();
        let output = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("Kairo couldn't open the game."))?;
        if let Some(errors) = child.stderr.take() {
            crate::logging::forward_worker_stderr(errors)
                .context("Kairo couldn't open the game.")?;
        }
        let mut window = Self {
            child: Some(child),
            input,
        };
        window.write(&serde_json::to_string(job)?);
        let (reports, receiver) = mpsc::unbounded_channel();
        std::thread::Builder::new()
            .name("yapfast-game-reports".into())
            .stack_size(256 << 10)
            .spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    match serde_json::from_str(&line) {
                        Ok(report) => {
                            if reports.send(report).is_err() {
                                return;
                            }
                        }
                        Err(error) => tracing::warn!(%error, "unknown report of a game's window"),
                    }
                }
            })
            .context("Kairo couldn't open the game.")?;
        Ok((window, receiver))
    }

    fn tell(&mut self, control: &Control) {
        if let Ok(line) = serde_json::to_string(control) {
            self.write(&line);
        }
    }

    /// Brings the window forward. Windows lets a process do that only with
    /// the word of the one in front, which Kairo is: the person just asked
    /// it to.
    fn front(&mut self) {
        #[cfg(windows)]
        if let Some(child) = &self.child {
            use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
            // SAFETY: it takes a process id, and no pointer.
            let _ = unsafe { AllowSetForegroundWindow(child.id()) };
        }
        self.tell(&Control::Front);
    }

    /// Writes a line to the window. One that's gone is noticed by its
    /// output ending.
    fn write(&mut self, line: &str) {
        if let Some(input) = &mut self.input {
            let _ = writeln!(input, "{line}").and_then(|()| input.flush());
        }
    }
}

impl Drop for Window {
    /// Its input ending closes the window; one that doesn't close is ended,
    /// by a thread that waits for it so nothing else does.
    fn drop(&mut self) {
        self.tell(&Control::Close);
        self.input = None;
        let Some(mut child) = self.child.take() else {
            return;
        };
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        let waits = std::thread::Builder::new()
            .name("yapfast-game-closing".into())
            .stack_size(128 << 10)
            .spawn(move || {
                let deadline = Instant::now() + CLOSING;
                while Instant::now() < deadline {
                    if !matches!(child.try_wait(), Ok(None)) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                tracing::warn!("a game's window didn't close; ending it");
                let _ = child.kill();
                let _ = child.wait();
            });
        if let Err(error) = waits {
            tracing::warn!(%error, "could not wait for a game's window to close");
        }
    }
}
