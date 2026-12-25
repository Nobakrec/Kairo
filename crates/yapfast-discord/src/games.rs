//! Discord's games, which its API calls Activities: web pages an application
//! serves from `{application}.discordsays.com`. Discord's client shows one in
//! a frame and talks with it over `postMessage`, as its Embedded App SDK
//! expects.
//!
//! This is what Discord's servers say of them: the games going on in
//! channels (EMBEDDED_ACTIVITY_UPDATE_V2 and a server's
//! `activity_instances`), and the address a game's page loads from.
//! [`bridge`] is the other side of the talk with the page. See
//! docs/discord/games.md.

use std::sync::Arc;

use serde_json::{Value, json};
use url::form_urlencoded;

pub mod bridge;

/// Discord's Wordle, and Gartic Phone.
pub const WORDLE: &str = "1211781489931452447";
pub const GARTIC_PHONE: &str = "1007373802981822582";

/// The games Kairo offers to start, by application id and name.
pub const OFFERED: [(&str, &str); 2] = [(WORDLE, "Wordle"), (GARTIC_PHONE, "Gartic Phone")];

/// What a game is called, when it's one Kairo offers.
pub fn name(application: &str) -> Option<&'static str> {
    OFFERED
        .iter()
        .find(|(id, _)| *id == application)
        .map(|(_, name)| *name)
}

/// A game going on in a channel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// What tells it from every other: `i-{instance}-gc-{server}-{channel}`,
    /// or `i-{instance}-pc-{channel}` in a DM.
    pub id: String,
    pub instance: String,
    pub launch: String,
    pub application: String,
    /// Its channel as Discord's games name one: [`Self::id`]'s end.
    pub location: String,
    pub channel: String,
    /// None in a DM or a group DM.
    pub guild: Option<String>,
    pub players: Vec<Player>,
}

/// Someone playing, and the gateway session they play from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub user: String,
    pub session: String,
}

impl Game {
    /// An embedded activity instance object, as
    /// EMBEDDED_ACTIVITY_UPDATE_V2 and `activity_instances` give it.
    pub fn parse(value: &Value) -> Option<Self> {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let location = &value["location"];
        let application = text(&value["application_id"]).filter(|id| snowflake(id))?;
        let id = text(&value["composite_instance_id"])?;
        // `i-{instance}-{location}`, which says both again.
        let (instance, place) = id.strip_prefix("i-")?.split_once('-')?;
        Some(Self {
            instance: instance.to_owned(),
            launch: text(&value["launch_id"]).unwrap_or_else(|| instance.to_owned()),
            application,
            location: place.to_owned(),
            id: id.clone(),
            channel: text(&location["channel_id"])?,
            guild: text(&location["guild_id"]),
            players: value["participants"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|player| {
                    Some(Player {
                        user: text(&player["user_id"])?,
                        session: text(&player["session_id"]).unwrap_or_default(),
                    })
                })
                .collect(),
        })
    }

    /// Whether `user` plays it from the gateway session `session`.
    pub fn played_from(&self, user: &str, session: &str) -> bool {
        self.players
            .iter()
            .any(|player| player.user == user && player.session == session)
    }

    /// Who plays it, each once: someone on two clients counts as one.
    pub fn people(&self) -> Vec<&str> {
        let mut people: Vec<&str> = Vec::with_capacity(self.players.len());
        for player in &self.players {
            if !people.contains(&player.user.as_str()) {
                people.push(&player.user);
            }
        }
        people
    }
}

/// The games going on in the channels this account sees, which snapshots
/// share while none changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Games(Arc<Vec<Arc<Game>>>);

impl Games {
    /// Those in `channel`.
    pub fn in_channel<'a>(&'a self, channel: &'a str) -> impl Iterator<Item = &'a Arc<Game>> {
        self.0.iter().filter(move |game| game.channel == channel)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<Game>> {
        self.0.iter()
    }

    /// Takes in a game as it is now, and whether it's new here. One nobody
    /// plays any more is over, and goes.
    pub(crate) fn update(&mut self, game: Arc<Game>) -> bool {
        let known = self.0.iter().position(|other| other.id == game.id);
        if game.players.is_empty() {
            if let Some(at) = known {
                Arc::make_mut(&mut self.0).remove(at);
            }
            return false;
        }
        match known {
            Some(at) if self.0[at] == game => {}
            Some(at) => Arc::make_mut(&mut self.0)[at] = game,
            None => Arc::make_mut(&mut self.0).push(game),
        }
        known.is_none()
    }

    /// Takes in every game going on in a server, as it's listed.
    pub(crate) fn seed(&mut self, guild: &str, games: &[Value]) {
        let listed: Vec<_> = games
            .iter()
            .filter_map(Game::parse)
            .filter(|game| !game.players.is_empty())
            .map(Arc::new)
            .collect();
        let here = |game: &Arc<Game>| game.guild.as_deref() == Some(guild);
        if listed.is_empty() && !self.0.iter().any(here) {
            return;
        }
        let games = Arc::make_mut(&mut self.0);
        games.retain(|game| !here(game));
        games.extend(listed);
    }

    /// Forgets the games of a server this account left.
    pub(crate) fn forget(&mut self, guild: &str) {
        self.seed(guild, &[]);
    }
}

/// Where a game's page loads from, and the only origin its messages come
/// from. The application's id is a snowflake, as [`Game::parse`] checks.
pub fn origin(application: &str) -> String {
    format!("https://{application}.discordsays.com")
}

/// The parameters a game's page loads with, as Discord's client gives them:
/// they're in its address, and go to it again once it loaded. `ticket` lets
/// the page's server know the account through Discord's proxy, and `frame`
/// is this window's own id, which the page's messages name.
pub fn parameters(game: &Game, ticket: Option<&str>, frame: &str) -> Value {
    let mut parameters = json!({
        "instance_id": game.id,
        "location_id": game.location,
        "launch_id": game.launch,
        "channel_id": game.channel,
    });
    if let Some(guild) = &game.guild {
        parameters["guild_id"] = json!(guild);
    }
    if let Some(ticket) = ticket {
        parameters["discord_proxy_ticket"] = json!(ticket);
    }
    parameters["frame_id"] = json!(frame);
    parameters["platform"] = json!("desktop");
    parameters["discord_shim"] = json!("1");
    parameters
}

/// The address of a game's page, with its [`parameters`].
pub fn address(application: &str, parameters: &Value) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());
    for (name, value) in parameters.as_object().into_iter().flatten() {
        query.append_pair(name, value.as_str().unwrap_or_default());
    }
    format!("{}/?{}", origin(application), query.finish())
}

/// Why a game didn't start, by INTERACTION_FAILURE's `reason_code`.
pub fn failure_reason(code: u64) -> &'static str {
    match code {
        2 => "The game didn't answer. Try again.",
        8 | 19 => "Games can't start in this kind of channel.",
        9 => "Games can't start in the AFK channel.",
        10 => "This server is too big for this game.",
        11 => "This game is age-restricted.",
        12 => "This server wants a higher verification level from you first.",
        13 | 18 => "You aren't allowed to start this game here.",
        15 | 16 => "This game isn't on computers.",
        20 => "This game isn't in your region.",
        _ => "The game didn't start. Try again.",
    }
}

/// Starting a game takes adding its app first, to this account or a server.
#[derive(Debug)]
pub struct NeedsApp {
    /// The query of the authorization that adds it, as
    /// [`crate::oauth::Request::parse`] reads one.
    pub query: String,
}

impl NeedsApp {
    /// How `application` is added, by the application object Discord gives:
    /// to the account where it can be, as Discord's client asks, and
    /// otherwise to a server, `guild` first.
    pub fn of(application: &str, value: &Value, guild: Option<&str>) -> Self {
        let kinds = &value["integration_types_config"];
        let account = kinds.get("1");
        let wants = match account {
            Some(account) => &account["oauth2_install_params"],
            None if kinds.get("0").is_some() => &kinds["0"]["oauth2_install_params"],
            None => &value["install_params"],
        };
        let mut scopes: Vec<_> = wants["scopes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if scopes.is_empty() {
            scopes.push("applications.commands");
        }
        let mut query = form_urlencoded::Serializer::new(String::new());
        query
            .append_pair("client_id", application)
            .append_pair("scope", &scopes.join(" "));
        if account.is_some() {
            query.append_pair("integration_type", "1");
        } else {
            if let Some(permissions) = wants["permissions"].as_str() {
                query.append_pair("permissions", permissions);
            }
            if let Some(guild) = guild {
                query.append_pair("guild_id", guild);
            }
        }
        Self {
            query: query.finish(),
        }
    }
}

impl std::fmt::Display for NeedsApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Add this game to your account first.")
    }
}

impl std::error::Error for NeedsApp {}

/// A Discord snowflake, which names a game's site.
pub(crate) fn snowflake(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(players: &[(&str, &str)]) -> Value {
        json!({
            "application_id": WORDLE,
            "composite_instance_id": "i-5-gc-1-2",
            "instance_id": "5",
            "launch_id": "5",
            "location": {"id": "gc-1-2", "kind": "gc", "channel_id": "2", "guild_id": "1"},
            "participants": players
                .iter()
                .map(|(user, session)| json!({"user_id": user, "session_id": session, "nonce": null}))
                .collect::<Vec<_>>(),
        })
    }

    fn update(games: &mut Games, players: &[(&str, &str)]) -> bool {
        games.update(Arc::new(Game::parse(&game(players)).unwrap()))
    }

    #[test]
    fn a_games_app_is_added_to_the_account_or_a_server() {
        use crate::oauth::Request;

        let query = |value: Value| NeedsApp::of("5", &value, Some("9")).query;
        let bot = json!({"scopes": ["bot", "applications.commands"], "permissions": "2048"});
        let account = query(json!({
            "integration_types_config": {
                "0": {"oauth2_install_params": bot},
                "1": {"oauth2_install_params": {"scopes": ["applications.commands"], "permissions": "0"}},
            },
        }));
        let asks = Request::parse(&account).unwrap();
        assert!(asks.user_install && asks.guild.is_none());
        assert_eq!(asks.scopes, ["applications.commands"]);

        let server =
            query(json!({"integration_types_config": {"0": {"oauth2_install_params": bot}}}));
        assert_eq!(query(json!({"install_params": bot})), server);
        let asks = Request::parse(&server).unwrap();
        assert!(asks.guild_install() && !asks.user_install);
        assert_eq!(
            (asks.guild.as_deref(), asks.permissions),
            (Some("9"), Some(2048))
        );

        // One Discord says nothing of still gets its command.
        let plain = Request::parse(&query(json!({}))).unwrap();
        assert_eq!(plain.scopes, ["applications.commands"]);
    }

    #[test]
    fn a_game_is_new_once_and_ends_with_its_last_player() {
        let mut games = Games::default();
        assert!(update(&mut games, &[("7", "a")]));
        assert!(!update(&mut games, &[("7", "a"), ("8", "b"), ("8", "c")]));
        let playing: Vec<_> = games.in_channel("2").collect();
        assert_eq!(playing.len(), 1);
        assert_eq!(playing[0].people(), ["7", "8"]);
        assert!(playing[0].played_from("8", "c"));
        assert!(!playing[0].played_from("7", "c"));
        assert_eq!(games.in_channel("3").count(), 0);
        assert!(!update(&mut games, &[]));
        assert!(games.is_empty());
        // The end of one it never knew is no start.
        assert!(!update(&mut games, &[]));
    }

    #[test]
    fn a_servers_list_replaces_its_games_and_no_others() {
        let mut games = Games::default();
        let mut elsewhere = Game::parse(&game(&[("7", "a")])).unwrap();
        elsewhere.id = "i-6-pc-9".into();
        elsewhere.guild = None;
        elsewhere.channel = "9".into();
        games.update(Arc::new(elsewhere));
        games.seed("1", &[game(&[("8", "b")]), game(&[])]);
        assert_eq!(games.in_channel("2").count(), 1);
        games.forget("1");
        assert_eq!(games.in_channel("2").count(), 0);
        assert_eq!(games.in_channel("9").count(), 1);
    }

    #[test]
    fn a_games_page_loads_as_discords_client_loads_it() {
        let game = Game::parse(&game(&[("7", "a")])).unwrap();
        let parameters = parameters(&game, Some("a b"), "frame");
        assert_eq!(
            address(&game.application, &parameters),
            "https://1211781489931452447.discordsays.com/?channel_id=2&discord_proxy_ticket=a+b&discord_shim=1&frame_id=frame&guild_id=1&instance_id=i-5-gc-1-2&launch_id=5&location_id=gc-1-2&platform=desktop"
        );
    }

    #[test]
    fn a_game_names_its_site_by_a_snowflake_only() {
        let mut value = game(&[("7", "a")]);
        value["application_id"] = json!("evil.example/");
        assert_eq!(Game::parse(&value), None);
        value["application_id"] = json!("");
        assert_eq!(Game::parse(&value), None);
    }
}
