//! What a game's page asks of Kairo, and what it's told: the client's side of
//! the talk Discord's Embedded App SDK has from inside the page. Messages are
//! `[opcode, payload]`; a payload is a command with a `nonce` its answer
//! names, or an event. See <https://docs.discord.food/topics/rpc> and
//! docs/discord/games.md.
//!
//! The page is somebody else's program, so what it gets is small: who is
//! playing, and what the person allowed it with Discord's own authorization.
//! This account's login never goes near it.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::{Semaphore, mpsc, oneshot};

use super::{Game, Share};
use crate::{
    message::Names,
    oauth,
    ready::{PRIVATE, permission},
    service::{Discord, Snapshot, VoiceMember},
};

/// The opcodes of the page's messages and Kairo's.
const HANDSHAKE: u64 = 0;
const FRAME: u64 = 1;
const CLOSE: u64 = 2;

/// Error codes, as Discord's client answers with.
const UNKNOWN: u64 = 1000;
const INVALID_PAYLOAD: u64 = 4000;
const INVALID_COMMAND: u64 = 4002;
const INVALID_EVENT: u64 = 4004;
const INVALID_CHANNEL: u64 = 4005;
const INVALID_PERMISSIONS: u64 = 4006;
const INVALID_CLIENT: u64 = 4007;
const INVALID_TOKEN: u64 = 4009;
const INVALID_USER: u64 = 4010;
const OAUTH2: u64 = 5000;
const PURCHASE_CANCELED: u64 = 5008;
const RATE_LIMITED: u64 = 5011;

/// Any of these scopes shows a game who talks in its voice channel.
const VOICE: [&str; 2] = ["rpc", "rpc.voice.read"];

/// How many of a page's commands are carried out together; more wait.
const TOGETHER: usize = 8;

/// How long after the person said no to a link a page's next one is refused
/// without asking, so a page can't keep them from closing its question; and
/// after they closed something to share, or a picture to pick, as long as
/// Discord's client takes.
const NO_MORE_LINKS: Duration = Duration::from_secs(5);
const NO_MORE_SHARES: Duration = Duration::from_secs(1);

/// The most letters of a game's own a message shares.
const MESSAGE: usize = 1000;

/// What a game's window does next.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Gives the page this message.
    Say(Value),
    /// Asks the person, whose answer goes to [`Bridge::answered`].
    Ask { id: u64, question: Question },
    /// Has the person send something on, or not, which goes to
    /// [`Bridge::answered`].
    Share { id: u64, what: Share },
    /// Has the person pick a picture, which goes to [`Bridge::picked`].
    Pick,
    /// Opens a link the person agreed to.
    Open(String),
    /// Tells the person something for a moment.
    Tell(std::borrow::Cow<'static, str>),
    /// The game ended itself.
    Close,
}

/// Something a game needs the person's word for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub lines: Vec<String>,
    pub yes: &'static str,
    pub no: &'static str,
}

/// The application behind a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub name: String,
    /// It installs to an account, rather than only to servers, which is how
    /// Discord's client then authorizes it.
    pub user_install: bool,
    /// Its page may open links itself: the person is asked about each.
    pub links: bool,
}

/// The apps that open links themselves in Discord's client, besides those
/// with ads, whose clicks lead nowhere here. The last is Watch Together.
const LINKS: [&str; 4] = [
    "755600276941176913",
    "880218832743055411",
    "1050941315912835122",
    "880218394199220334",
];

impl Application {
    /// The application object Discord gives for `id`.
    pub fn parse(id: &str, value: &Value) -> Self {
        Self {
            id: id.to_owned(),
            name: value["name"].as_str().unwrap_or("Game").to_owned(),
            user_install: value["integration_types_config"].get("1").is_some(),
            links: LINKS.contains(&id),
        }
    }
}

/// Why a command failed, as the page is told.
#[derive(Debug, PartialEq, Eq)]
struct Failure(u64, String);

type Answer = Result<Value, Failure>;

fn failed<T>(code: u64, message: impl Into<String>) -> Result<T, Failure> {
    Err(Failure(code, message.into()))
}

#[derive(Default)]
struct State {
    game: Arc<Game>,
    /// The page shook hands: until then it's told nothing.
    open: bool,
    /// What the person allowed the game, once it proved so with its token.
    scopes: Vec<String>,
    /// The events the page asked for.
    subscribed: Vec<&'static str>,
    /// What the page was last told of who plays, and of who is in voice.
    players: Value,
    voice: HashMap<String, Value>,
    /// The question on screen, and what the person was given to send on.
    question: Option<(u64, oneshot::Sender<bool>)>,
    share: Option<(u64, oneshot::Sender<bool>)>,
    asked: u64,
    /// A picture is being picked.
    picking: Option<oneshot::Sender<Option<PathBuf>>>,
    refused: Option<Instant>,
    /// What the game was refused, for the log to say once each.
    refusals: Vec<(String, u64)>,
}

/// The most refusals the log says of a game.
const REFUSALS: usize = 30;

/// Kairo's side of the talk with one game's page.
pub struct Bridge {
    discord: Discord,
    application: Application,
    /// This window's own id, which the page's messages name.
    frame: String,
    window: mpsc::UnboundedSender<Do>,
    state: Mutex<State>,
    turns: Semaphore,
    /// Held while a question shows: one at a time.
    asking: tokio::sync::Mutex<()>,
}

/// The events a page may ask for, with the scopes that show them, any of
/// which will do; none for those every game may have.
const EVENTS: [(&str, &[&str]); 14] = [
    (PLAYERS, &[]),
    (LAYOUT, &[]),
    ("ACTIVITY_PIP_MODE_UPDATE", &[]),
    ("ORIENTATION_UPDATE", &[]),
    ("THERMAL_STATE_UPDATE", &[]),
    ("ACTIVITY_JOIN", &[]),
    ("ENTITLEMENT_CREATE", &[]),
    ("QUEST_ENROLLMENT_STATUS_UPDATE", &["identify"]),
    ("RELATIONSHIP_UPDATE", &["relationships.read"]),
    (ME, &["identify"]),
    (MY_MEMBER, &["guilds.members.read"]),
    (VOICE_STATE, &VOICE),
    (SPEAKING, &VOICE),
    (SILENT, &VOICE),
];
const PLAYERS: &str = "ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE";
const LAYOUT: &str = "ACTIVITY_LAYOUT_MODE_UPDATE";
const ME: &str = "CURRENT_USER_UPDATE";
const MY_MEMBER: &str = "CURRENT_GUILD_MEMBER_UPDATE";
const VOICE_STATE: &str = "VOICE_STATE_UPDATE";
const SPEAKING: &str = "SPEAKING_START";
const SILENT: &str = "SPEAKING_STOP";

impl Bridge {
    /// The talk with the page of `game`, whose window does what `window`
    /// gets.
    pub fn new(
        discord: Discord,
        application: Application,
        game: Arc<Game>,
        frame: String,
        window: mpsc::UnboundedSender<Do>,
    ) -> Arc<Self> {
        Arc::new(Self {
            discord,
            application,
            frame,
            window,
            state: Mutex::new(State {
                game,
                ..State::default()
            }),
            turns: Semaphore::new(TOGETHER),
            asking: tokio::sync::Mutex::default(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands the window something to do; one that's gone has nothing left to.
    fn window(&self, next: Do) {
        let _ = self.window.send(next);
    }

    fn say(&self, frame: Value) {
        self.window(Do::Say(json!([FRAME, frame])));
    }

    fn dispatch(&self, event: &str, data: Value) {
        self.say(json!({"cmd": "DISPATCH", "evt": event, "nonce": null, "data": data}));
    }

    /// Takes in a message from the page.
    pub fn said(self: &Arc<Self>, message: Value) {
        let Value::Array(mut parts) = message else {
            return;
        };
        if parts.len() < 2 {
            return;
        }
        let payload = parts.swap_remove(1);
        match parts[0].as_u64() {
            Some(HANDSHAKE) => self.handshake(&payload),
            Some(FRAME) => self.command(payload),
            Some(CLOSE) => self.window(Do::Close),
            _ => {}
        }
    }

    /// The page says who it is, which has to be the game this window is for.
    fn handshake(&self, payload: &Value) {
        let text = |name: &str| payload[name].as_str().unwrap_or_default();
        let wrong = if payload["v"] != 1 || payload.get("encoding").is_some_and(|it| it != "json") {
            Some((INVALID_PAYLOAD, "Invalid handshake"))
        } else if text("client_id") != self.application.id {
            Some((INVALID_CLIENT, "Invalid Client ID"))
        } else if text("frame_id") != self.frame {
            Some((INVALID_PAYLOAD, "Invalid Frame ID"))
        } else {
            None
        };
        if let Some((code, message)) = wrong {
            tracing::warn!(message, "a game's page didn't start as it should");
            self.window(Do::Say(json!([CLOSE, {"code": code, "message": message}])));
            return;
        }
        let snapshot = self.snapshot();
        let mut user = json!({
            "id": snapshot.user_id,
            "username": "",
            "discriminator": "0",
        });
        if let Some(me) = &snapshot.user_id {
            let names = snapshot.names.read();
            user["username"] = json!(names.username(me).unwrap_or_default());
            // The SDK takes no null here.
            if let Some(avatar) = names.avatar_hash(me) {
                user["avatar"] = json!(avatar);
            }
        }
        {
            // A page that loaded again starts over.
            let mut state = self.state();
            state.open = true;
            state.scopes.clear();
            state.subscribed.clear();
            state.players = Value::Null;
            state.voice.clear();
        }
        self.dispatch(
            "READY",
            json!({
                "v": 1,
                "config": {
                    "cdn_host": "cdn.discordapp.com",
                    "api_endpoint": "//discord.com/api",
                    "environment": "production",
                },
                "user": user,
            }),
        );
    }

    /// Carries out a command, and answers it by its nonce. One that asks
    /// nobody is answered at once, in order; the others when they're done.
    fn command(self: &Arc<Self>, payload: Value) {
        if !self.state().open {
            return;
        }
        if let Some(answer) = self.at_once(&payload) {
            self.answer(&payload, answer);
            return;
        }
        let bridge = self.clone();
        tokio::spawn(async move {
            let _turn = bridge.turns.acquire().await;
            let answer = bridge.in_time(&payload).await;
            bridge.answer(&payload, answer);
        });
    }

    fn answer(&self, payload: &Value, answer: Answer) {
        let (cmd, nonce) = (&payload["cmd"], &payload["nonce"]);
        let event = payload["evt"].as_str().unwrap_or_default();
        let subscribed = cmd == "SUBSCRIBE" && answer.is_ok();
        match answer {
            Ok(data) => {
                self.say(json!({"cmd": cmd, "data": data, "evt": null, "nonce": nonce}));
            }
            Err(Failure(code, message)) => {
                self.log_refusal(cmd.as_str().unwrap_or_default(), event, code);
                self.say(json!({
                    "cmd": cmd,
                    "evt": "ERROR",
                    "nonce": nonce,
                    "data": {"code": code, "message": message},
                }));
            }
        }
        if subscribed {
            self.first(event);
        }
    }

    /// The answer to a command that takes no waiting, or none for the others.
    fn at_once(&self, payload: &Value) -> Option<Answer> {
        let args = &payload["args"];
        let ok = |value: Value| Some(Ok(value));
        match payload["cmd"].as_str().unwrap_or_default() {
            // The page's own console, which it sends all of.
            "CAPTURE_LOG" => {
                let message = args["message"].as_str().unwrap_or_default();
                let message: String = message.chars().take(300).collect();
                tracing::debug!(target: "yapfast::game", message, "game");
                ok(Value::Null)
            }
            "SUBSCRIBE" => Some(self.subscribe(payload["evt"].as_str().unwrap_or_default())),
            "UNSUBSCRIBE" => {
                let event = payload["evt"].as_str().unwrap_or_default();
                self.state().subscribed.retain(|known| *known != event);
                ok(json!({"evt": event}))
            }
            "SET_CONFIG" => ok(json!({
                "use_interactive_pip": args["use_interactive_pip"] == true,
            })),
            "SET_ORIENTATION_LOCK_STATE" => ok(Value::Null),
            "ENCOURAGE_HW_ACCELERATION" => ok(json!({"enabled": true})),
            "GET_PLATFORM_BEHAVIORS" => ok(json!({})),
            "USER_SETTINGS_GET_LOCALE" => Some(
                self.allowed(&["identify"])
                    .map(|()| json!({"locale": crate::client::LOCALE})),
            ),
            "GET_CONTEXT" => {
                let game = self.state().game.clone();
                let mut surface = json!({"type": 0, "channel_id": game.channel});
                if let Some(guild) = &game.guild {
                    surface["guild_id"] = json!(guild);
                }
                ok(json!({"surface": surface, "launch": {}, "platform": "desktop"}))
            }
            "GET_USER" => Some(self.allowed(&["identify"]).and_then(|()| {
                let Some(user) = args["id"].as_str() else {
                    return failed(INVALID_PAYLOAD, "id is required");
                };
                let snapshot = self.snapshot();
                let names = snapshot.names.read();
                Ok(names
                    .username(user)
                    .map_or(Value::Null, |_| person(&names, user)))
            })),
            "GET_CURRENT_USER" => Some(self.allowed(&["identify"]).map(|()| self.me())),
            "GET_CURRENT_USER_GUILD_MEMBER" => Some(
                self.allowed(&["guilds.members.read"])
                    .and_then(|()| self.my_member(args["guild_id"].as_str())),
            ),
            "GET_CHANNEL" => Some(
                self.allowed(&["rpc", "guilds", "guilds.channels.read"])
                    .and_then(|()| self.channel(args["channel_id"].as_str())),
            ),
            "GET_CHANNEL_PERMISSIONS" => Some(
                self.allowed(&["guilds.members.read", "guilds.channels.read"])
                    .and_then(|()| self.permissions()),
            ),
            "GET_RELATIONSHIPS" => Some(self.allowed(&["relationships.read"]).map(|()| {
                let snapshot = self.snapshot();
                let names = snapshot.names.read();
                let friends: Vec<_> = snapshot
                    .friends
                    .iter()
                    .map(|user| json!({"type": 1, "user": person(&names, user)}))
                    .collect();
                json!({"relationships": friends})
            })),
            "SET_ACTIVITY" => Some(self.allowed(&["rpc", "rpc.activities.write"]).map(|()| {
                // Not shown on this account's profile: Discord shows the
                // game itself there while it's played.
                let mut activity = args["activity"].clone();
                if activity.is_object() {
                    activity["name"] = json!(self.application.name);
                    activity["type"] = json!(activity["type"].as_u64().unwrap_or(0));
                    activity["application_id"] = json!(self.application.id);
                    if let Some(activity) = activity.as_object_mut() {
                        activity.remove("buttons");
                    }
                }
                activity
            })),
            "GET_SKUS_EMBEDDED" => ok(json!({"skus": []})),
            "GET_SELECTED_VOICE_CHANNEL" => Some(self.allowed(&VOICE).and_then(|()| {
                let snapshot = self.snapshot();
                let channel = self.state().game.channel.clone();
                let here = snapshot.voice.get(&channel).is_some_and(|members| {
                    let me = snapshot.user_id.as_ref();
                    members.iter().any(|member| Some(&member.user_id) == me)
                });
                if here {
                    self.channel(Some(&channel))
                } else {
                    Ok(Value::Null)
                }
            })),
            "OPEN_USER_PROFILE" => ok(json!({"opened": false})),
            // Discord's client answers as its dialog opens.
            "OPEN_INVITE_DIALOG" => Some(self.may_invite().and_then(|()| {
                self.share(Share::Invite(self.application.id.clone()))
                    .map(|_| Value::Null)
            })),
            "START_PURCHASE" => {
                self.window(Do::Tell("Kairo can't buy things in games. Discord can.".into()));
                Some(failed(PURCHASE_CANCELED, "Purchase was canceled"))
            }
            "SHARE_LINK"
            | "OPEN_SHARE_MOMENT_DIALOG"
            | "INITIATE_IMAGE_UPLOAD"
            | "AUTHORIZE"
            | "AUTHENTICATE"
            | "GET_ACTIVITY_INSTANCE_CONNECTED_PARTICIPANTS"
            // What SDKs before 1.0 called it.
            | "GET_INSTANCE_CONNECTED_PARTICIPANTS"
            | "GET_ENTITLEMENTS_EMBEDDED"
            | "REQUEST_PROXY_TICKET_REFRESH"
            | "OPEN_EXTERNAL_LINK" => None,
            _ => Some(failed(INVALID_COMMAND, "Invalid command")),
        }
    }

    /// The answer to a command that asks Discord or the person.
    async fn in_time(&self, payload: &Value) -> Answer {
        let args = &payload["args"];
        match payload["cmd"].as_str().unwrap_or_default() {
            "AUTHORIZE" => self.authorize(args).await,
            "AUTHENTICATE" => self.authenticate(args).await,
            "GET_ENTITLEMENTS_EMBEDDED" => {
                let owned = self
                    .discord
                    .entitlements(&self.application.id)
                    .await
                    .or_else(|error| {
                        tracing::debug!(failure = ?crate::api::request_failure(&error), "could not ask what's bought in a game");
                        failed(INVALID_COMMAND, "Kairo couldn't ask Discord")
                    })?;
                Ok(json!({"entitlements": owned}))
            }
            "REQUEST_PROXY_TICKET_REFRESH" => {
                let channel = self.state().game.channel.clone();
                self.discord
                    .game_ticket(&self.application.id, &channel)
                    .await
                    .map(|ticket| json!({"ticket": ticket}))
                    .or_else(|error| failed(INVALID_COMMAND, error.to_string()))
            }
            "SHARE_LINK" => {
                let Some(message) = args["message"].as_str() else {
                    return failed(INVALID_PAYLOAD, "message is required");
                };
                // A game doesn't get to call everyone.
                let message: String = message
                    .replace("@everyone", "@\u{200b}everyone")
                    .replace("@here", "@\u{200b}here")
                    .chars()
                    .take(MESSAGE)
                    .collect();
                let me = self.snapshot().user_id.clone();
                let link = super::link(&self.application.id, me.as_deref(), args);
                let sent = self.share(Share::Link { message, link })?;
                let sent = sent.await.unwrap_or(false);
                Ok(json!({"success": sent, "didCopyLink": false, "didSendMessage": sent}))
            }
            "OPEN_SHARE_MOMENT_DIALOG" => {
                let picture = args["mediaUrl"].as_str().unwrap_or_default();
                if !crate::api::on_cdn(picture) {
                    return failed(INVALID_PAYLOAD, "mediaUrl must be a Discord CDN url");
                }
                let _ = self.share(Share::Picture(picture.to_owned()))?.await;
                Ok(Value::Null)
            }
            "INITIATE_IMAGE_UPLOAD" => self.upload_picture().await,
            "OPEN_EXTERNAL_LINK" => {
                let opened = self
                    .open_link(args["url"].as_str().unwrap_or_default())
                    .await;
                Ok(json!({"opened": opened}))
            }
            _ => {
                let game = self.state().game.clone();
                self.discord.learn_players(&game).await;
                Ok(self.players(&game))
            }
        }
    }

    /// Whether the person allowed the game any of `scopes`.
    fn allowed(&self, scopes: &[&str]) -> Result<(), Failure> {
        let state = self.state();
        if scopes.is_empty()
            || state
                .scopes
                .iter()
                .any(|known| scopes.contains(&known.as_str()))
        {
            return Ok(());
        }
        failed(INVALID_PERMISSIONS, "Not authenticated or invalid scope")
    }

    fn subscribe(&self, event: &str) -> Answer {
        let Some((event, scopes)) = EVENTS.iter().find(|(name, _)| *name == event) else {
            return failed(INVALID_EVENT, "Invalid event");
        };
        self.allowed(scopes)?;
        let mut state = self.state();
        if !state.subscribed.contains(event) {
            state.subscribed.push(event);
        }
        Ok(json!({"evt": event}))
    }

    /// What a page that just asked for `event` is told of it first, as
    /// Discord's client tells how things stand.
    fn first(&self, event: &str) {
        match event {
            LAYOUT => self.dispatch(event, json!({"layout_mode": 0})),
            "ACTIVITY_PIP_MODE_UPDATE" => self.dispatch(event, json!({"is_pip_mode": false})),
            PLAYERS => {
                let game = self.state().game.clone();
                let players = self.players(&game);
                self.state().players = players.clone();
                self.dispatch(event, players);
            }
            ME => self.dispatch(event, self.me()),
            MY_MEMBER => {
                let guild = self.state().game.guild.clone();
                if let Ok(member) = self.my_member(guild.as_deref())
                    && !member.is_null()
                {
                    self.dispatch(event, member);
                }
            }
            VOICE_STATE => {
                self.state().voice.clear();
                self.voice_changed(&self.snapshot());
            }
            _ => {}
        }
    }

    /// Asks the person something, one question at a time. A window that
    /// closes meanwhile answers no.
    async fn ask(&self, question: Question) -> bool {
        let _turn = self.asking.lock().await;
        let (answer, answered) = oneshot::channel();
        let id = {
            let mut state = self.state();
            state.asked += 1;
            state.question = Some((state.asked, answer));
            state.asked
        };
        self.window(Do::Ask { id, question });
        answered.await.unwrap_or(false)
    }

    /// The person's answer to the question `id`, or whether they sent on
    /// what they were given by it. Whether that still waited for one.
    pub fn answered(&self, id: u64, yes: bool) -> bool {
        let answer = {
            let mut state = self.state();
            let asked = |waits: &mut (u64, _)| waits.0 == id;
            let shared = state.share.take_if(asked);
            if shared.is_some() && !yes {
                state.refused = Some(Instant::now());
            }
            shared.or_else(|| state.question.take_if(asked))
        };
        let waited = answer.is_some();
        if let Some((_, answer)) = answer {
            let _ = answer.send(yes);
        }
        waited
    }

    /// The window closed: whatever it was asked is answered with no.
    pub fn end(&self) {
        let mut state = self.state();
        state.open = false;
        state.question = None;
        state.share = None;
        state.picking = None;
    }

    /// Whether the person said no to something the page asked for `within`
    /// so long.
    fn refused(&self, within: Duration) -> bool {
        let refused = self.state().refused;
        refused.is_some_and(|at| at.elapsed() < within)
    }

    /// Gives the person something to send on, in place of the last; what
    /// comes says whether they did.
    fn share(&self, what: Share) -> Result<oneshot::Receiver<bool>, Failure> {
        if self.refused(NO_MORE_SHARES) {
            return failed(RATE_LIMITED, "A share dialog was opened too recently");
        }
        let (answer, answered) = oneshot::channel();
        let id = {
            let mut state = self.state();
            state.asked += 1;
            state.share = Some((state.asked, answer));
            state.asked
        };
        self.window(Do::Share { id, what });
        Ok(answered)
    }

    /// Has the person pick a picture, and uploads it for the page to show.
    async fn upload_picture(&self) -> Answer {
        let (pick, picked) = oneshot::channel();
        let refused = self.refused(NO_MORE_SHARES);
        {
            let mut state = self.state();
            if refused || state.picking.is_some() {
                return failed(RATE_LIMITED, "Upload canceled");
            }
            state.picking = Some(pick);
        }
        self.window(Do::Pick);
        let Ok(Some(path)) = picked.await else {
            self.state().refused = Some(Instant::now());
            return failed(UNKNOWN, "Upload canceled");
        };
        let channel = self.state().game.channel.clone();
        let uploaded = self
            .discord
            .upload_game_picture(&self.application.id, &channel, &path)
            .await;
        uploaded.map_or_else(
            |error| {
                tracing::warn!(failure = ?crate::api::request_failure(&error), "could not upload a picture for a game");
                self.window(Do::Tell(error.to_string().into()));
                failed(UNKNOWN, "Failed to upload image")
            },
            |url| Ok(json!({"image_url": url})),
        )
    }

    /// The picture the person picked, or none.
    pub fn picked(&self, path: Option<PathBuf>) {
        let picking = self.state().picking.take();
        if let Some(picking) = picking {
            let _ = picking.send(path);
        }
    }

    /// Whether this account may invite people to the game's channel, which
    /// the person is told if not.
    fn may_invite(&self) -> Result<(), Failure> {
        if self.state().game.guild.is_none() {
            self.window(Do::Tell("Invites only work in servers.".into()));
            return failed(INVALID_CHANNEL, "Invalid channel");
        }
        if self.permission_bits() & permission::CREATE_INSTANT_INVITE == 0 {
            self.window(Do::Tell("You aren't allowed to invite people here.".into()));
            return failed(INVALID_PERMISSIONS, "No invite permissions");
        }
        Ok(())
    }

    /// Logs what a game was refused, once each: what Kairo doesn't do yet
    /// shows there.
    fn log_refusal(&self, command: &str, event: &str, code: u64) {
        let what: String = format!("{command} {event}").chars().take(60).collect();
        let refusal = (what, code);
        let mut state = self.state();
        if state.refusals.len() < REFUSALS && !state.refusals.contains(&refusal) {
            let (what, game) = (refusal.0.trim(), &self.application.name);
            tracing::info!(game, what, code, "a game was refused something");
            state.refusals.push(refusal);
        }
    }

    /// Opens a link in the person's browser if they say so.
    pub async fn open_link(&self, link: &str) -> bool {
        let Some(link) = url::Url::parse(link)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
        else {
            return false;
        };
        if self.refused(NO_MORE_LINKS) {
            return false;
        }
        let yes = self
            .ask(Question {
                title: "Open this link in your browser?".into(),
                lines: vec![link.to_string()],
                yes: "Open",
                no: "Not now",
            })
            .await;
        if yes {
            self.window(Do::Open(link.into()));
        } else {
            self.state().refused = Some(Instant::now());
        }
        yes
    }

    /// Lets the game know who the person is, through Discord's
    /// authorization, once they allow it. A game allowed the same before
    /// that asks not to bother them isn't asked about again.
    async fn authorize(&self, args: &Value) -> Answer {
        let text = |name: &str| args[name].as_str().map(str::to_owned);
        if args["client_id"] != self.application.id.as_str() {
            return failed(INVALID_CLIENT, "Invalid Client ID");
        }
        if text("response_type").is_some_and(|kind| kind != "code") {
            return failed(OAUTH2, "OAuth2 Error: response_type must be code");
        }
        let mut scopes = words(&args["scope"]);
        scopes.append(&mut words(&args["scopes"]));
        scopes.dedup();
        if scopes.is_empty() {
            return failed(OAUTH2, "OAuth2 Error: invalid_scope");
        }
        // These need a server or a channel picked, which no game does.
        if let Some(scope) = scopes
            .iter()
            .find(|scope| matches!(scope.as_str(), "bot" | "webhook.incoming"))
        {
            tracing::warn!(scope, "a game asked for something Kairo can't allow");
            return failed(OAUTH2, "OAuth2 Error: invalid_scope");
        }
        // One Kairo has no words for shows by its name; Discord knows it, or
        // refuses it.
        let lines = scopes
            .iter()
            .map(|scope| match oauth::scope_wants(scope) {
                Some(wants) => wants.to_owned(),
                None => format!("Use {scope}"),
            })
            .collect();
        let request = oauth::Request {
            client: self.application.id.clone(),
            scopes,
            response_type: Some("code".into()),
            redirect_uri: None,
            code_challenge: text("code_challenge"),
            code_challenge_method: text("code_challenge_method"),
            state: text("state"),
            nonce: text("nonce"),
            permissions: None,
            guild: None,
            guild_locked: false,
            user_install: self.application.user_install,
        };
        let refused = |error: anyhow::Error| Failure(OAUTH2, format!("OAuth2 Error: {error}"));
        let preview = self
            .discord
            .oauth_preview(&request)
            .await
            .map_err(refused)?;
        let known = preview.authorized && args["prompt"] == "none";
        if !known
            && !self
                .ask(Question {
                    title: format!("{} wants to", preview.name),
                    lines,
                    yes: "Allow",
                    no: "Not now",
                })
                .await
        {
            return failed(OAUTH2, "OAuth2 Error: access_denied");
        }
        let location = self
            .discord
            .authorize_oauth(&request, None)
            .await
            .map_err(refused)?;
        url::Url::parse(&location)
            .ok()
            .and_then(|location| {
                let code = location.query_pairs().find(|(name, _)| name == "code")?;
                Some(json!({"code": code.1}))
            })
            .ok_or_else(|| Failure(OAUTH2, "OAuth2 Error: no code".into()))
    }

    /// The game proves what it was allowed, with the token its server got
    /// for the code [`Self::authorize`] gave.
    async fn authenticate(&self, args: &Value) -> Answer {
        let Some(token) = args["access_token"]
            .as_str()
            .filter(|token| !token.is_empty())
        else {
            return failed(INVALID_TOKEN, "Invalid access token");
        };
        let owner = self.discord.token_owner(token).await.map_err(|error| {
            tracing::debug!(%error, "Discord didn't know a game's token");
            Failure(INVALID_TOKEN, "Invalid access token".into())
        })?;
        let application = &owner["application"];
        if application["id"] != self.application.id.as_str() {
            return failed(INVALID_CLIENT, "Token does not match current application");
        }
        let me = self.snapshot().user_id.clone();
        let user = &owner["user"];
        if user["id"]
            .as_str()
            .is_some_and(|id| Some(id) != me.as_deref())
        {
            return failed(INVALID_USER, "Token does not match current user");
        }
        let mut shown = self.me();
        for name in [
            "username",
            "discriminator",
            "avatar",
            "global_name",
            "public_flags",
        ] {
            if let Some(value) = user.get(name) {
                shown[name] = value.clone();
            }
        }
        let scopes = words(&owner["scopes"]);
        let answer = json!({
            "access_token": token,
            "user": shown,
            "scopes": scopes,
            "expires": owner["expires"].as_str().unwrap_or_default(),
            "application": {
                "id": self.application.id,
                "name": application["name"].as_str().unwrap_or(&self.application.name),
                "description": application["description"].as_str().unwrap_or_default(),
                "icon": application["icon"],
            },
        });
        self.state().scopes = scopes;
        Ok(answer)
    }

    fn snapshot(&self) -> Arc<Snapshot> {
        self.discord.snapshots().borrow().clone()
    }

    /// This account, as the page sees people.
    fn me(&self) -> Value {
        let snapshot = self.snapshot();
        let names = snapshot.names.read();
        person(&names, snapshot.user_id.as_deref().unwrap_or_default())
    }

    /// Who plays, with their nicknames in the game's server.
    fn players(&self, game: &Game) -> Value {
        let snapshot = self.snapshot();
        let names = snapshot.names.read();
        let guild = game.guild.as_deref().unwrap_or(PRIVATE);
        let players: Vec<_> = game
            .people()
            .into_iter()
            .map(|user| {
                let mut player = person(&names, user);
                if let Some(nickname) = names.nickname(guild, user) {
                    player["nickname"] = json!(nickname);
                }
                player
            })
            .collect();
        json!({"participants": players})
    }

    /// The game as it is now: who plays may have changed.
    pub fn game_changed(self: &Arc<Self>, game: Arc<Game>) {
        self.state().game = game;
        let bridge = self.clone();
        tokio::spawn(async move { bridge.players_changed().await });
    }

    /// Tells the page who plays now, once their names are known, if it asked
    /// and that isn't what it was last told.
    async fn players_changed(&self) {
        let game = self.state().game.clone();
        self.discord.learn_players(&game).await;
        // Who plays may have changed again meanwhile.
        let game = self.state().game.clone();
        let players = self.players(&game);
        {
            let mut state = self.state();
            if !state.open || !state.subscribed.contains(&PLAYERS) || state.players == players {
                return;
            }
            state.players = players.clone();
        }
        self.dispatch(PLAYERS, players);
    }

    /// Tells the page who changed in its voice channel since it was last
    /// told, if it asked.
    pub fn voice_changed(&self, snapshot: &Snapshot) {
        let mut changed = Vec::new();
        {
            let mut state = self.state();
            if !state.open || !state.subscribed.contains(&VOICE_STATE) {
                return;
            }
            let names = snapshot.names.read();
            let channel = state.game.channel.clone();
            let now: HashMap<_, _> = snapshot
                .voice
                .get(&channel)
                .into_iter()
                .flatten()
                .map(|member| (member.user_id.clone(), voice_state(&names, member)))
                .collect();
            for (user, voice) in &now {
                if state.voice.get(user) != Some(voice) {
                    let mut voice = voice.clone();
                    voice["channel_id"] = json!(channel);
                    changed.push(voice);
                }
            }
            state.voice = now;
        }
        for voice in changed {
            self.dispatch(VOICE_STATE, voice);
        }
    }

    /// Tells the page someone in its voice channel started or stopped
    /// talking, if it asked.
    pub fn talks(&self, user: &str, talking: bool) {
        let event = if talking { SPEAKING } else { SILENT };
        let channel = {
            let state = self.state();
            if !state.open || !state.subscribed.contains(&event) {
                return;
            }
            state.game.channel.clone()
        };
        self.dispatch(event, json!({"channel_id": channel, "user_id": user}));
    }

    /// This account's profile in a server.
    fn my_member(&self, guild: Option<&str>) -> Answer {
        let snapshot = self.snapshot();
        let (Some(guild), Some(me)) = (guild, snapshot.user_id.as_deref()) else {
            return failed(INVALID_PAYLOAD, "guild_id is required");
        };
        let Some(server) = snapshot.servers.iter().find(|server| server.id == guild) else {
            return Ok(Value::Null);
        };
        let names = snapshot.names.read();
        Ok(json!({
            "user_id": me,
            "guild_id": guild,
            "nick": names.nickname(guild, me),
            "avatar": null,
            "avatar_decoration_data": null,
            "banner": null,
            "roles": names.roles(guild, me),
            "joined_at": server.joined_at,
            "premium_since": null,
            "communication_disabled_until": null,
            "pending": false,
            "flags": 0,
        }))
    }

    /// A channel of the game's server, or its own in a DM. Any other is as
    /// if it weren't there.
    fn channel(&self, id: Option<&str>) -> Answer {
        let Some(id) = id else {
            return failed(INVALID_PAYLOAD, "channel_id is required");
        };
        let game = self.state().game.clone();
        let snapshot = self.snapshot();
        let mut channel = match &game.guild {
            Some(guild) => {
                let server = snapshot.servers.iter().find(|server| server.id == *guild);
                let found = server.and_then(|server| server.channel(id));
                let Some(found) = found.filter(|found| !found.obfuscated) else {
                    return failed(INVALID_CHANNEL, "Invalid channel id");
                };
                let kind = if server
                    .is_some_and(|server| server.voice_channels().any(|voice| voice.id == id))
                {
                    if found.stage { 13 } else { 2 }
                } else {
                    0
                };
                json!({
                    "id": id,
                    "type": found.channel_type.unwrap_or(kind),
                    "guild_id": guild,
                    "name": found.name,
                    "topic": found.topic.as_deref().unwrap_or_default(),
                    "position": found.position,
                    "user_limit": found.voice_limit.map_or(0, std::num::NonZeroU8::get),
                })
            }
            None => {
                self.allowed(&["rpc", "dm_channels.read"])?;
                let dm = snapshot
                    .conversations
                    .iter()
                    .find(|dm| dm.id == id && id == game.channel);
                let Some(dm) = dm else {
                    return failed(INVALID_CHANNEL, "Invalid channel id");
                };
                json!({
                    "id": id,
                    "type": if dm.group { 3 } else { 1 },
                    "name": if dm.group { dm.name.as_str() } else { "" },
                })
            }
        };
        let names = snapshot.names.read();
        let voice: Vec<_> = snapshot
            .voice
            .get(id)
            .filter(|_| self.allowed(&VOICE).is_ok())
            .into_iter()
            .flatten()
            .map(|member| voice_state(&names, member))
            .collect();
        channel["voice_states"] = json!(voice);
        channel["messages"] = json!([]);
        Ok(channel)
    }

    /// What this account may do in the game's channel, as bits in decimal.
    fn permissions(&self) -> Answer {
        Ok(json!({"permissions": self.permission_bits().to_string()}))
    }

    fn permission_bits(&self) -> u64 {
        let game = self.state().game.clone();
        let snapshot = self.snapshot();
        match &game.guild {
            Some(guild) => {
                let server = snapshot.servers.iter().find(|server| server.id == *guild);
                let me = snapshot.user_id.as_deref().unwrap_or_default();
                let names = snapshot.names.read();
                server
                    .and_then(|server| {
                        let channel = server.channel(&game.channel)?;
                        Some(server.channel_permissions(&channel, me, names.roles(guild, me)))
                    })
                    .unwrap_or_default()
            }
            None => {
                permission::VIEW_CHANNEL
                    | permission::SEND_MESSAGES
                    | permission::EMBED_LINKS
                    | permission::ATTACH_FILES
                    | permission::READ_MESSAGE_HISTORY
                    | permission::CONNECT
                    | permission::SPEAK
            }
        }
    }
}

/// The words of an OAuth2 list, given as one text or as a list.
fn words(list: &Value) -> Vec<String> {
    match list {
        Value::String(list) => list.split_whitespace().map(str::to_owned).collect(),
        Value::Array(list) => list
            .iter()
            .filter_map(|word| word.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// Someone, as the SDK's user object has them.
fn person(names: &Names, user: &str) -> Value {
    json!({
        "id": user,
        "username": names.username(user).or_else(|| names.user_name(user)).unwrap_or("Someone"),
        "global_name": names.user_name(user),
        "discriminator": "0",
        "avatar": names.avatar_hash(user),
        "avatar_decoration_data": null,
        "bot": names.is_bot(user),
        "flags": 0,
        "public_flags": 0,
    })
}

/// Someone in voice, as the SDK's voice state has them.
fn voice_state(names: &Names, member: &VoiceMember) -> Value {
    json!({
        "mute": false,
        "nick": member.name,
        "volume": 100,
        "user": person(names, &member.user_id),
        "voice_state": {
            "mute": member.server_muted,
            "deaf": member.server_deafened,
            "self_mute": member.muted && !member.server_muted,
            "self_deaf": member.deafened && !member.server_deafened,
            "suppress": member.speaking_blocked,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_come_as_one_text_or_a_list() {
        assert_eq!(words(&json!("identify guilds")), ["identify", "guilds"]);
        assert_eq!(words(&json!(["identify", 4])), ["identify"]);
        assert!(words(&Value::Null).is_empty());
    }

    #[test]
    fn an_application_installs_to_accounts_when_it_says_so() {
        let app = Application::parse(
            "5",
            &json!({"name": "Wordle", "integration_types_config": {"0": {}, "1": {}}}),
        );
        assert!(app.user_install && app.name == "Wordle");
        let app = Application::parse(
            "5",
            &json!({"name": "Old", "integration_types_config": {"0": {}}}),
        );
        assert!(!app.user_install);
    }
}
