//! Discord's games: those going on in the channel on screen, starting and
//! joining one, and the one played here, whose window is a process of its
//! own ([`crate::games`]). See docs/discord/games.md.

use yapfast_discord::games::{Game, name};

use super::*;

/// The game played here, or starting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayedGame {
    /// The channel or DM it's played in.
    pub room: String,
    pub application: String,
    pub name: String,
    /// Its window is open.
    pub open: bool,
}

/// A game going on in a channel, as the line over its conversation says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameHere {
    pub application: String,
    pub name: String,
    /// Who plays, by the names shown in the channel.
    pub players: Vec<String>,
    /// This account plays it here, and whether its window is open yet.
    pub mine: Option<bool>,
}

/// What a game Kairo knows no name of is called.
const NAMELESS: &str = "A game";

impl AppState {
    /// The games going on in `room`, the one played here first, even before
    /// Discord says it started.
    pub fn games_here(&self, room: &str) -> Vec<GameHere> {
        let mine = self.game.as_ref().filter(|game| game.room == room);
        let place = crate::discord::parse_room(room);
        let mut here: Vec<_> = place
            .into_iter()
            .flat_map(|(guild, channel)| {
                self.games
                    .in_channel(channel)
                    .map(move |game| self.game_here(guild, game, mine))
            })
            .collect();
        if let Some(mine) = mine
            && !here.iter().any(|game| game.mine.is_some())
        {
            here.push(GameHere {
                application: mine.application.clone(),
                name: mine.name.clone(),
                players: Vec::new(),
                mine: Some(mine.open),
            });
        }
        here.sort_by_key(|game| game.mine.is_none());
        here
    }

    fn game_here(&self, guild: &str, game: &Game, mine: Option<&PlayedGame>) -> GameHere {
        let me = self.discord_user.as_deref();
        let names = self
            .discord_names
            .as_ref()
            .map(yapfast_discord::service::SharedNames::read);
        let named = |user| names.as_ref().and_then(|names| names.name(guild, user));
        let mut players: Vec<_> = game
            .people()
            .into_iter()
            .filter(|user| Some(*user) != me)
            .map(|user| named(user).unwrap_or("Someone").to_owned())
            .collect();
        players.sort_unstable_by_key(|name| name.to_lowercase());
        GameHere {
            application: game.application.clone(),
            name: self.game_name(&game.application),
            players,
            mine: mine
                .filter(|mine| mine.application == game.application)
                .map(|mine| mine.open),
        }
    }

    fn game_name(&self, application: &str) -> String {
        name(application)
            .or_else(|| self.game_names.get(application).map(String::as_str))
            .unwrap_or(NAMELESS)
            .to_owned()
    }
}

impl Application {
    /// Starts a game in `room`, or joins the one going on there. Its app was
    /// `added` just now to do so, or that's to be found out.
    pub(super) fn play_game(
        &mut self,
        room: String,
        application: String,
        added: bool,
    ) -> Vec<Effect> {
        if crate::discord::parse_room(&room).is_none() || !snowflake(&application) {
            return vec![];
        }
        let known = self.state.game.as_ref();
        if known.is_some_and(|game| game.room == room && game.application == application) {
            return self.focus_game();
        }
        self.state.game = Some(PlayedGame {
            name: self.state.game_name(&application),
            room: room.clone(),
            application: application.clone(),
            open: false,
        });
        if self.state.preview {
            return vec![];
        }
        vec![game_command(DiscordCommand::PlayGame {
            room,
            application,
            added,
        })]
    }

    /// Brings the window of the game played here forward, once it's open.
    pub(super) fn focus_game(&self) -> Vec<Effect> {
        match &self.state.game {
            Some(game) if game.open => vec![game_command(DiscordCommand::FocusGame)],
            _ => vec![],
        }
    }

    pub(super) fn leave_game(&mut self) -> Vec<Effect> {
        match self.state.game.take() {
            Some(_) if !self.state.preview => vec![game_command(DiscordCommand::LeaveGame)],
            _ => vec![],
        }
    }

    pub(super) fn game_event(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::GameOpened {
                room,
                application,
                name,
            } => {
                self.state.game = Some(PlayedGame {
                    room,
                    application,
                    name,
                    open: true,
                });
            }
            Event::GameClosed(why) => {
                self.state.game = None;
                if why.is_some() {
                    self.state.notice = why;
                }
            }
            Event::GameFailed { room, reason } => {
                // Another may have started since.
                if self
                    .state
                    .game
                    .take_if(|game| !game.open && game.room == room)
                    .is_some()
                {
                    self.state.notice = Some(reason);
                }
            }
            Event::GameNeedsApp {
                room,
                application,
                query,
            } => {
                let waits = self
                    .state
                    .game
                    .take_if(|game| !game.open && game.room == room);
                if waits.is_some() {
                    let effects = self.open_oauth_link(query);
                    if let Some(dialog) = &mut self.state.oauth {
                        dialog.game = Some((room, application));
                    }
                    return effects;
                }
            }
            Event::GameNamed { application, name } => {
                self.state.game_names.insert(application, name);
            }
            Event::GameLink(link) => return vec![Effect::OpenPage(link)],
            _ => {}
        }
        vec![]
    }

    /// Asks what the games in the channel on screen are called, those Kairo
    /// has no name for, once each.
    pub(super) fn name_games(&mut self) -> Vec<Effect> {
        let state = &mut self.state;
        let channel = state
            .selected
            .as_deref()
            .and_then(crate::discord::parse_room)
            .map(|(_, channel)| channel);
        let Some(channel) = channel.filter(|_| !state.games.is_empty()) else {
            return vec![];
        };
        let mut asked = vec![];
        for game in state.games.in_channel(channel) {
            if name(&game.application).is_none()
                && !state.game_names.contains_key(&game.application)
            {
                state
                    .game_names
                    .insert(game.application.clone(), NAMELESS.to_owned());
                asked.push(game_command(DiscordCommand::NameGame {
                    application: game.application.clone(),
                }));
            }
        }
        asked
    }
}

fn game_command(command: DiscordCommand) -> Effect {
    Effect::Backend(Command::Discord(command))
}

/// Whether `application` is an id of Discord's.
fn snowflake(application: &str) -> bool {
    !application.is_empty()
        && application.len() <= 20
        && application.bytes().all(|byte| byte.is_ascii_digit())
}
