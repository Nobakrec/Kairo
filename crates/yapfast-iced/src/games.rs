//! Kairo's Discord games: the line over a conversation for a game going on
//! in its channel, with Join or, for the one played here, Show and Leave.
//! Play a Game (`game_picker.rs`) starts one, from the composer's + and the
//! call's game button (`call/popups/activities.rs`). The game itself has a
//! window of its own (`yapfast_core::games`). See docs/discord/games.md.

use std::time::Duration;

use iced::{Element, Length, Task, widget::operation, widget::text};
use yapfast_core::{
    application::{Action, GameHere},
    games::available,
};

use crate::{
    after,
    app::{App, Message},
    controls::{Kind, action},
    game_picker,
    pictures::Icon,
    sync::Scroll,
};

/// How long after the last letter a search is looked for further.
const STOPPED: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub enum Event {
    /// Open Play a Game, for a game in this room; search it; scroll it; or
    /// close it.
    Pick(String),
    Search(String),
    /// She stopped typing this, a moment ago: look for more by it.
    Find(String),
    Scrolled(Scroll),
    Close,
    /// Start a game in a channel, or join the one going on there.
    Play {
        room: String,
        application: String,
    },
    /// Bring the window of the game played here forward.
    Show,
    /// Close it, which leaves the game.
    Leave,
}

pub fn update(app: &mut App, event: Event) -> Task<Message> {
    if let Event::Scrolled(scroll) = event {
        app.games_scroll = Some(scroll);
        return app.ask();
    }
    crate::call::popups::close_popup(app);
    let (act, then) = match event {
        Event::Pick(room) => (
            Action::PickGame(room),
            operation::focus(game_picker::SEARCH),
        ),
        Event::Search(query) => {
            let find = Message::Games(Event::Find(query.clone()));
            let then = [game_picker::to_top(), after(STOPPED, find)];
            (Action::SearchGames(query), Task::batch(then))
        }
        Event::Find(query) => {
            let pick = app.client.state().pick_game.as_ref();
            if pick.is_none_or(|pick| pick.query != query) {
                return Task::none();
            }
            (Action::MoreGames, Task::none())
        }
        Event::Play { room, application } => {
            game_picker::played(app, &application);
            (Action::PlayGame { room, application }, Task::none())
        }
        Event::Show => (Action::FocusGame, Task::none()),
        Event::Leave => (Action::LeaveGame, Task::none()),
        Event::Close | Event::Scrolled(_) => (Action::CloseGames, Task::none()),
    };
    let open = app.client.state().pick_game.is_some();
    let icons = open.then(|| game_picker::icons(app));
    app.client.dispatch(act);
    let back = match icons {
        Some(icons) if app.client.state().pick_game.is_none() => {
            game_picker::release(app, icons);
            crate::composer::refocus(app)
        }
        _ => Task::none(),
    };
    Task::batch([app.sync(), then, back])
}

/// Whether games may be started in the conversation on screen: one of
/// Discord's, where this account may write.
pub fn offered(ctx: crate::ctx::Ctx<'_>) -> bool {
    let state = ctx.state;
    available()
        && state.selected_room().is_some_and(|room| {
            room.network == yapfast_core::network::Network::Discord && state.writable(room)
        })
}

/// Whether a game is going on in the call this account is in.
pub fn going(ctx: crate::ctx::Ctx<'_>) -> bool {
    let state = ctx.state;
    let channel = state
        .voice
        .room
        .as_deref()
        .and_then(yapfast_core::discord::parse_room)
        .map(|(_, channel)| channel);
    available() && channel.is_some_and(|channel| state.games.in_channel(channel).next().is_some())
}

/// The lines for the games in the conversation on screen.
pub fn bars<'a>(ctx: crate::ctx::Ctx<'a>) -> Vec<Element<'a, Message>> {
    let state = ctx.state;
    if state.games.is_empty() && state.game.is_none() || !available() {
        return Vec::new();
    }
    let Some(room) = state.selected.as_deref() else {
        return Vec::new();
    };
    state
        .games_here(room)
        .into_iter()
        .map(|game| bar(ctx, room, game))
        .collect()
}

fn bar<'a>(ctx: crate::ctx::Ctx<'a>, room: &str, game: GameHere) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let button = |label, kind, event: Event| -> Element<'a, Message> {
        action(theme, label, kind, Some(Message::Games(event)))
            .small()
            .into()
    };
    let ends = match game.mine {
        Some(open) => {
            let mut ends = vec![button("Leave", Kind::Ghost, Event::Leave)];
            if open {
                ends.insert(0, button("Show", Kind::Plain, Event::Show));
            }
            ends
        }
        None => vec![button(
            "Join",
            Kind::Primary,
            Event::Play {
                room: room.to_owned(),
                application: game.application.clone(),
            },
        )],
    };
    let hidden = ctx.privacy.covers(crate::privacy::Detail::DisplayNames);
    crate::banners::strip(
        ctx,
        Some(
            ctx.look
                .glyph(Icon::Gamepad, crate::banners::LEAD, theme.accent)
                .into(),
        ),
        text(words(&game, hidden))
            .size(15)
            .color(theme.text)
            .width(Length::Fill)
            .into(),
        ends,
    )
}

/// What a game's line says: `Wordle · Ann and Bob are playing`.
fn words(game: &GameHere, hidden: bool) -> String {
    let name = &game.name;
    match who(game, hidden) {
        _ if game.mine == Some(false) => format!("Starting {name}..."),
        Some(who) => format!("{name} · {who}"),
        None => name.clone(),
    }
}

/// Who plays a game: `Ann and Bob are playing`. With names `hidden`, as
/// streamer mode has them, how many. None while nobody's known to.
pub fn who(game: &GameHere, hidden: bool) -> Option<String> {
    let players = &game.players;
    let mine = game.mine.is_some();
    let who = match players.as_slice() {
        [] if mine => return Some("You're playing".to_owned()),
        [] => return None,
        _ if hidden => match players.len() + usize::from(mine) {
            1 => "1 person".to_owned(),
            count => format!("{count} people"),
        },
        [one] if mine => format!("You and {one}"),
        [one] => one.clone(),
        [one, two] if !mine => format!("{one} and {two}"),
        [one, others @ ..] if mine => format!("You, {one} and {} more", others.len()),
        [one, two, others @ ..] => format!("{one}, {two} and {} more", others.len()),
    };
    let are = if !mine && players.len() == 1 {
        "is"
    } else {
        "are"
    };
    Some(format!("{who} {are} playing"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(players: &[&str], mine: Option<bool>) -> GameHere {
        GameHere {
            application: "5".into(),
            name: "Wordle".into(),
            players: players.iter().map(|&name| name.to_owned()).collect(),
            mine,
        }
    }

    #[test]
    fn a_games_line_says_who_plays() {
        let says = |players: &[&str], mine| words(&game(players, mine), false);
        assert_eq!(says(&["Ann"], None), "Wordle · Ann is playing");
        assert_eq!(
            says(&["Ann", "Bob"], None),
            "Wordle · Ann and Bob are playing"
        );
        assert_eq!(
            says(&["Ann", "Bob", "Cy", "Di"], None),
            "Wordle · Ann, Bob and 2 more are playing"
        );
        assert_eq!(says(&[], Some(false)), "Starting Wordle...");
        assert_eq!(says(&[], Some(true)), "Wordle · You're playing");
        assert_eq!(says(&[], None), "Wordle");
        assert_eq!(
            says(&["Ann"], Some(true)),
            "Wordle · You and Ann are playing"
        );
        assert_eq!(
            says(&["Ann", "Bob", "Cy"], Some(true)),
            "Wordle · You, Ann and 2 more are playing"
        );
        assert_eq!(
            words(&game(&["Ann", "Bob"], Some(true)), true),
            "Wordle · 3 people are playing"
        );
        assert_eq!(
            words(&game(&["Ann"], None), true),
            "Wordle · 1 person is playing"
        );
    }
}
