//! Discord's games: those there are to start, those going on in the channel
//! on screen, starting and joining one, and the one played here, whose window
//! is a process of its own ([`crate::games`]), with what it shares. See
//! docs/discord/games.md.

use yapfast_discord::games::{ALWAYS, Game, Offered, Share, always, name};

use super::{place_search::name_score, *};

/// How long Discord's list of games is good for, as in its client.
const OFFER_KEPT_MS: u64 = 6 * 3600 * 1000;

/// The games there are to start: those Kairo always offers, until Discord's
/// list comes.
#[derive(Clone, Debug)]
pub struct OfferedGames {
    pub games: Vec<Offered>,
    /// Discord was asked for its list.
    pub asking: bool,
    /// Why it gave none.
    pub error: Option<String>,
    came_ms: Option<u64>,
}

impl Default for OfferedGames {
    fn default() -> Self {
        Self {
            games: always(),
            asking: false,
            error: None,
            came_ms: None,
        }
    }
}

/// The fewest letters looked for among all of Discord's games.
const FIND: usize = 2;

/// Play a Game, while it's open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickGame {
    /// The channel or DM the game is for.
    pub room: String,
    pub query: String,
    /// More that the search found, among all of Discord's games, and whether
    /// they're being looked for.
    pub found: Vec<Offered>,
    pub finding: bool,
}

/// Something the game played here has the person send on, with the dialog
/// that forwards messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameShare {
    /// The game's own id for it, which its answer names.
    pub id: u64,
    pub game: String,
    pub what: Share,
    /// Some of those chosen got it already.
    pub sent: bool,
}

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

    /// The games Play a Game lists: with nothing searched for, those played
    /// lately, `recent`, then those Kairo always has, then the others in
    /// Discord's order; otherwise those that match, the best first, and then
    /// what else was found.
    pub fn listed_games<'a>(&'a self, recent: &'a [Offered]) -> Vec<&'a Offered> {
        let offered = &self.offered_games.games;
        let among = |games: &[&Offered], game: &Offered| {
            let mut games = games.iter();
            games.any(|known| known.application == game.application)
        };
        // One Discord's launcher doesn't have is as it was when played.
        let mut games: Vec<_> = offered.iter().collect();
        for game in recent {
            if !among(&games, game) {
                games.push(game);
            }
        }
        let pick = self.pick_game.as_ref();
        let query = pick.map_or("", |pick| pick.query.trim()).to_lowercase();
        if query.is_empty() {
            games.sort_by_key(|game| {
                let played = recent.iter().map(|recent| recent.application.as_str());
                let always = ALWAYS.iter().map(|(id, _)| *id);
                let place = played.chain(always).position(|id| id == game.application);
                place.unwrap_or(usize::MAX)
            });
            return games;
        }
        let mut found: Vec<_> = games
            .into_iter()
            .filter_map(|game| {
                let score = match name_score(&game.name.to_lowercase(), &query) {
                    ..=1 if game.about.to_lowercase().contains(&query) => 2,
                    score => score,
                };
                (score > 0).then_some((score, game))
            })
            .collect();
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let mut games: Vec<_> = found.into_iter().map(|(_, game)| game).collect();
        // Others take the names of the launcher's own.
        let copies = |game: &Offered| {
            let mut offered = offered.iter();
            offered.any(|known| known.name.eq_ignore_ascii_case(&game.name))
        };
        let mut more: Vec<_> = pick
            .into_iter()
            .flat_map(|pick| &pick.found)
            .filter(|game| !among(&games, game) && !copies(game))
            .collect();
        more.sort_by_key(|game| std::cmp::Reverse(name_score(&game.name.to_lowercase(), &query)));
        games.extend(more);
        games
    }

    fn game_name(&self, application: &str) -> String {
        name(application)
            .or_else(|| self.known_game(application))
            .unwrap_or(NAMELESS)
            .to_owned()
    }

    /// What Discord said a game is called, if it did.
    fn known_game(&self, application: &str) -> Option<&str> {
        let mut games = self.offered_games.games.iter();
        games
            .find(|game| game.application == application)
            .map(|game| &game.name)
            .or_else(|| self.game_names.get(application))
            .map(String::as_str)
    }
}

impl Application {
    /// Opens Play a Game for `room`, and asks for Discord's list of them
    /// unless it came lately.
    pub(super) fn pick_game(&mut self, room: String) -> Vec<Effect> {
        self.state.pick_game = Some(PickGame {
            room,
            ..Default::default()
        });
        let offered = &mut self.state.offered_games;
        let fresh = offered
            .came_ms
            .is_some_and(|came| crate::clock::now_ms().saturating_sub(came) < OFFER_KEPT_MS);
        if offered.asking || fresh || self.state.preview {
            return vec![];
        }
        offered.asking = true;
        offered.error = None;
        vec![game_command(DiscordCommand::OfferGames)]
    }

    /// Searches Play a Game's list. More are looked for once she stops
    /// typing ([`Self::more_games`]).
    pub(super) fn search_games(&mut self, query: String) {
        let preview = self.state.preview;
        if let Some(pick) = &mut self.state.pick_game {
            pick.found.clear();
            pick.finding = !preview && query.trim().chars().count() >= FIND;
            pick.query = query;
        }
    }

    pub(super) fn more_games(&self) -> Vec<Effect> {
        let pick = self.state.pick_game.as_ref();
        let query = pick.filter(|pick| pick.finding && pick.found.is_empty());
        query.map_or_else(Vec::new, |pick| {
            let query = pick.query.trim().to_owned();
            vec![game_command(DiscordCommand::MoreGames(query))]
        })
    }

    /// Opens the room `link` leads to on a game's own website, in the game's
    /// window: somebody in `room` made it there.
    pub(super) fn join_game_room(&mut self, room: String, link: String) -> Vec<Effect> {
        let game = yapfast_discord::games::room_link(&link);
        game.map_or_else(Vec::new, |application| {
            self.start_game(room, application.to_owned(), false, Some(link))
        })
    }

    /// Starts a game in `room`, or joins the one going on there. Its app was
    /// `added` just now to do so, or that's to be found out.
    pub(super) fn play_game(
        &mut self,
        room: String,
        application: String,
        added: bool,
    ) -> Vec<Effect> {
        let known = self.state.game.as_ref();
        if known.is_some_and(|game| game.room == room && game.application == application) {
            self.state.pick_game = None;
            return self.focus_game();
        }
        self.start_game(room, application, added, None)
    }

    fn start_game(
        &mut self,
        room: String,
        application: String,
        added: bool,
        link: Option<String>,
    ) -> Vec<Effect> {
        if crate::discord::parse_room(&room).is_none() || !snowflake(&application) {
            return vec![];
        }
        // One only the search found keeps its name.
        let found = self.state.pick_game.take().into_iter();
        for game in found.flat_map(|pick| pick.found) {
            if game.application == application {
                self.state.game_names.insert(game.application, game.name);
            }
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
            link,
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
            Event::GamesOffered(result) => {
                let offered = &mut self.state.offered_games;
                offered.asking = false;
                match result {
                    Ok(games) => {
                        offered.games = games;
                        offered.came_ms = Some(crate::clock::now_ms());
                    }
                    Err(why) => offered.error = Some(why),
                }
            }
            Event::MoreGames { query, games } => {
                if let Some(pick) = &mut self.state.pick_game
                    && pick.query.trim() == query
                {
                    pick.found = games;
                    pick.finding = false;
                }
            }
            Event::GameShares { id, what } => return self.game_shares(id, what),
            Event::GameLink(link) => return vec![Effect::OpenPage(link)],
            _ => {}
        }
        vec![]
    }

    /// Opens the forward dialog for something the game played here shares,
    /// with the chat it's played in chosen. An invite goes to others.
    fn game_shares(&mut self, id: u64, what: Share) -> Vec<Effect> {
        let Some(game) = self.state.game.as_ref().filter(|game| game.open) else {
            return vec![];
        };
        let (room, name) = (game.room.clone(), game.name.clone());
        let quote = match &what {
            Share::Link { message, .. } => chat::plain_snippet(message),
            Share::Picture(_) => format!("A picture from {name}"),
            Share::Invite(_) | Share::Room(_) => format!("An invite to play {name}"),
        };
        let here = !matches!(what, Share::Invite(_))
            && self
                .state
                .rooms
                .iter()
                .any(|known| known.id == room && self.state.can_forward_to(&room, known));
        let chosen: Vec<_> = here.then(|| room.clone()).into_iter().collect();
        // Another one open goes: the person asked for this one last.
        let mut effects = self.dispatch(Action::CloseForward);
        self.state.forwarding = Some(Forwarding {
            room,
            quote,
            pinned: chosen.clone(),
            chosen,
            share: Some(GameShare {
                id,
                game: name,
                what,
                sent: false,
            }),
            ..Default::default()
        });
        effects.extend(self.ask_places_used());
        effects.push(Effect::ShowWindow);
        effects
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
            if name(&game.application).is_none() && state.known_game(&game.application).is_none() {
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
