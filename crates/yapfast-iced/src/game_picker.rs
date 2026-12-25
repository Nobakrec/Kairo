//! Play a Game: the games there are to start in a channel, DM or call, with
//! those played lately first, and a search, which finds any other Discord has
//! too. What it lists is the core's (`AppState::listed_games`). Icons load as
//! their rows come into view, and are let go of when it closes.

use iced::{
    Alignment, Element, Length, Task,
    widget::{button, column, container, row, text},
};
use yapfast_core::{
    application::{Action, AppState, GameHere},
    games::Offered,
};

use crate::{
    app::{App, Message},
    controls::{Kind, action, field},
    ctx::Ctx,
    dialog::dialog,
    elide::elide,
    fonts::MEDIUM,
    games::{Event, who},
    style::scrollbar,
    sync::Scroll,
    widgets::{Rows, scroll_view},
};

/// The search, for focus.
pub const SEARCH: &str = "games-search";
/// The dialog's width, a row's height and the list's, and an icon's.
const WIDTH: f32 = 460.0;
const ROW: f32 = 58.0;
const LIST: f32 = 6.5 * ROW;
const ICON: f32 = 40.0;
/// The games played that are kept, to list first.
const LATELY: usize = 6;

/// Keeps the game of `application`, if it's one listed, as the one played
/// last.
pub fn played(app: &mut App, application: &str) {
    let state = app.client.state();
    let lately = &mut app.layout.recent_games;
    let listed = state.listed_games(lately);
    let game = listed.iter().find(|game| game.application == application);
    let Some(game) = game.map(|&game| game.clone()) else {
        return;
    };
    lately.retain(|known| known.application != application);
    lately.insert(0, game);
    lately.truncate(LATELY);
    crate::layout::store(app.client.root(), "recent_games", &app.layout.recent_games);
}

/// What the dialog looks like its search is still at.
fn finding(state: &AppState) -> bool {
    state.pick_game.as_ref().is_some_and(|pick| pick.finding)
}

/// The rows of `count` to build, for how far the list is scrolled.
fn in_view(scroll: Option<Scroll>, count: usize) -> std::ops::Range<usize> {
    let scroll = scroll.unwrap_or(Scroll::new(LIST));
    let (from, to) = scroll.within(count as f32 * ROW).range(count, ROW, 0.0);
    from..to
}

/// The icons of the rows in view.
pub fn pictures(app: &App) -> Vec<String> {
    let state = app.client.state();
    if state.pick_game.is_none() {
        return Vec::new();
    }
    let games = state.listed_games(&app.layout.recent_games);
    games[in_view(app.games_scroll, games.len())]
        .iter()
        .filter_map(|game| game.icon.clone())
        .collect()
}

/// Every icon the list may have loaded.
pub fn icons(app: &App) -> Vec<String> {
    let state = app.client.state();
    let found = state.pick_game.iter().flat_map(|pick| &pick.found);
    let games = state.offered_games.games.iter().chain(found);
    games
        .chain(&app.layout.recent_games)
        .filter_map(|game| game.icon.clone())
        .collect()
}

/// Lets go of the list's `icons` now that it's closed, but those on screen
/// elsewhere.
pub fn release(app: &mut App, mut icons: Vec<String>) {
    app.games_scroll = None;
    let shown = app.pictures_shown(false);
    icons.retain(|url| !shown.contains(url));
    app.client.dispatch(Action::ReleasePictures(icons));
    app.win.pictures.prune();
}

/// Scrolls the list back to its start, as another search does.
pub fn to_top() -> Task<Message> {
    iced::widget::operation::scroll_to(
        LIST_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(0.0),
        },
    )
}

const LIST_ID: &str = "games-list";

/// The dialog over the dimmed window, while the core has it open.
pub fn view<'a>(scroll: Option<Scroll>, ctx: Ctx<'a>) -> Option<Element<'a, Message>> {
    let state = ctx.state;
    let pick = state.pick_game.as_ref()?;
    let theme = ctx.look.theme;
    let games = state.listed_games(&ctx.layout.recent_games);
    let play = |game: &Offered| {
        Message::Games(Event::Play {
            room: pick.room.clone(),
            application: game.application.clone(),
        })
    };
    let close = Message::Games(Event::Close);
    let call = state
        .rooms
        .iter()
        .any(|room| room.id == pick.room && room.voice);
    let join = if call {
        "Everyone in the call can join."
    } else {
        "Everyone in the chat can join."
    };
    let search = field(theme, SEARCH, "Search games", &pick.query, false, true)
        .on_input(|query| Message::Games(Event::Search(query)))
        .on_submit_maybe(games.first().map(|game| play(game)));

    let going = state.games_here(&pick.room);
    let hidden = ctx.privacy.covers(crate::privacy::Detail::DisplayNames);
    let mut rows = Rows::new(games.len() as f32 * ROW);
    for index in in_view(scroll, games.len()) {
        let game = games[index];
        let here = going
            .iter()
            .find(|going| going.application == game.application)
            .and_then(|going: &GameHere| who(going, hidden));
        rows.push(
            crate::app::key(&game.application),
            index as f32 * ROW,
            ROW,
            game_row(ctx, game, here, play(game)),
        );
    }
    let offered = &state.offered_games;
    let note = |words: String| text(words).size(14).color(theme.secondary);
    let list: Element<'a, Message> = if games.is_empty() {
        let words = if finding(state) {
            "Looking..."
        } else {
            "No game goes by that name."
        };
        container(note(words.to_owned()))
            .padding(8)
            .height(LIST)
            .into()
    } else {
        scroll_view(rows)
            .id(iced::widget::Id::new(LIST_ID))
            .on_vertical_viewport(|offset, height| {
                Message::Games(Event::Scrolled(Scroll { offset, height }))
            })
            .height(LIST)
            .style(scrollbar(theme))
            .into()
    };
    let mut body = column![
        ctx.look.dialog_head("Play a Game", close.clone()),
        text(join).size(14).color(theme.secondary),
        search,
        list
    ]
    .spacing(12)
    .padding(20);
    if offered.asking {
        body = body.push(note("Getting the rest from Discord...".to_owned()));
    } else if let Some(why) = &offered.error {
        let again = Message::Games(Event::Pick(pick.room.clone()));
        body = body.push(
            row![
                container(note(format!("Couldn't get the rest: {why}"))).width(Length::Fill),
                action(theme, "Try again", Kind::Plain, Some(again)).small(),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
    }
    let width = WIDTH.min(ctx.look.window.width - 48.0);
    Some(dialog(theme, body.into(), width, close))
}

/// A game: its icon, its name, and what it says of itself, or who's playing
/// it `here`.
fn game_row<'a>(
    ctx: Ctx<'a>,
    game: &'a Offered,
    here: Option<String>,
    play: Message,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let name = elide(game.name.as_str())
        .size(16)
        .font(MEDIUM)
        .color(theme.text);
    let mut words = column![name].spacing(2).width(Length::Fill);
    if let Some(who) = here {
        words = words.push(elide(who).size(13).color(theme.live));
    } else if !game.about.is_empty() {
        words = words.push(elide(game.about.as_str()).size(13).color(theme.muted));
    }
    let line = row![
        ctx.avatar(game.icon.as_deref(), &game.name, ICON, 10.0, 1.0),
        words
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let hover = theme.hover;
    button(
        container(line)
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    // Clear of the scrollbar.
    .padding(iced::Padding::from([0, 8]).right(16))
    .height(ROW)
    .width(Length::Fill)
    .on_press(play)
    .style(move |_, status| button::Style {
        background: crate::controls::lights(status).then(|| hover.into()),
        border: crate::style::round(6),
        ..Default::default()
    })
    .into()
}
