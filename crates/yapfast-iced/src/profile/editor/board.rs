//! Kairo: the profile editor's Board tab, where the main profile's game
//! lists are changed: games added from a search of the games Discord
//! knows, taken off and moved, what's said about the favourite, and lists
//! added or taken away. They save with the rest of the profile.

use iced::{
    Alignment, Element, Length, Size,
    widget::{Space, button, column, container, row, text},
};
use yapfast_core::{
    application::{BOARD_LISTS, BoardEdit, ProfileEditor, board_most},
    chat::{ProfileGame, ProfileWidget},
};

use crate::{
    app::Message,
    controls,
    fonts::{MEDIUM, SEMIBOLD},
    form,
    pictures::Icon,
    profile::look::Inks,
    style::{faded, rounded},
    widgets::Pic,
};

use super::{Editor, Event, message};

/// The search field's id, focused as it opens.
pub(super) const GAME_SEARCH: &str = "profile-edit-game-search";
/// The favourite's comment field.
const COMMENT: &str = "profile-edit-game-comment";

/// The board as it's edited, else as the profile has it.
pub(super) fn board<'a>(editor: &'a Editor, core: &'a ProfileEditor) -> &'a [ProfileWidget] {
    match &core.board {
        Some(board) => board,
        None => &editor.shown.look.profile().widgets,
    }
}

/// The covers the tab shows: the lists' games and what was found.
pub(super) fn pictures(editor: &Editor, core: &ProfileEditor) -> Vec<String> {
    let found = editor.adding.is_some().then_some(&core.games_found);
    board(editor, core)
        .iter()
        .flat_map(|widget| &widget.games)
        .chain(found.into_iter().flatten())
        .filter_map(|game| game.icon.clone())
        .collect()
}

pub(super) fn page<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    inks: &Inks,
) -> Element<'a, Message> {
    let board = board(editor, core);
    let mut page = column![
        text("Your Widgets")
            .size(13)
            .font(SEMIBOLD)
            .color(inks.ink2),
        text("Add games, move them, or take them off. Changes save with Save Changes.")
            .size(12)
            .color(inks.ink3),
    ]
    .spacing(12);
    for widget in board.iter().filter(|widget| widget.lists_games) {
        page = page.push(list_card(ctx, editor, core, widget, inks));
    }
    // What's on the board that isn't a list of games stays as it is.
    for widget in board.iter().filter(|widget| !widget.lists_games) {
        page = page.push(
            container(
                column![
                    text(widget.title.as_str())
                        .size(14)
                        .font(SEMIBOLD)
                        .color(inks.ink),
                    text("Kept as it is. Change it in Discord.")
                        .size(12)
                        .color(inks.ink3),
                ]
                .spacing(4),
            )
            .padding(12)
            .width(Length::Fill)
            .style({
                let tile = inks.tile;
                move |_| rounded(tile, 12)
            }),
        );
    }
    let missing: Vec<&str> = BOARD_LISTS
        .iter()
        .copied()
        .filter(|title| {
            !board
                .iter()
                .any(|widget| widget.lists_games && widget.title == *title)
        })
        .collect();
    if !missing.is_empty() {
        let mut adds = row![].spacing(8);
        for title in missing {
            adds = adds.push(pill(
                ctx,
                inks,
                Icon::Plus,
                title,
                message(Event::Board(BoardEdit::AddList(title.to_owned()))),
            ));
        }
        page = page.push(
            column![
                text("Add a widget")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(inks.ink2),
                adds.wrap(),
            ]
            .spacing(8),
        );
    }
    crate::widgets::scroll_view(page.padding(iced::Padding::ZERO.right(12)))
        .height(Length::Fill)
        .style(crate::style::scrollbar(ctx.look.theme))
        .into()
}

fn list_card<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    widget: &'a ProfileWidget,
    inks: &Inks,
) -> Element<'a, Message> {
    let title = widget.title.as_str();
    let most = board_most(title);
    let favourite = title == "Favorite Game";
    let count = if favourite {
        "Choose 1 game".to_owned()
    } else {
        format!("{} of {most} games", widget.games.len())
    };
    let head = row![
        column![
            text(title).size(14).font(SEMIBOLD).color(inks.ink),
            text(count).size(12).color(inks.ink3),
        ]
        .spacing(2)
        .width(Length::Fill),
        icon_button(
            ctx,
            inks,
            Icon::Trash,
            "Remove widget",
            Some(message(Event::Board(BoardEdit::RemoveList(
                title.to_owned()
            )))),
        ),
    ]
    .align_y(Alignment::Center);
    let mut card = column![head].spacing(8);
    let last = widget.games.len().saturating_sub(1);
    for (index, game) in widget.games.iter().enumerate() {
        let edit = |edit: BoardEdit| Some(message(Event::Board(edit)));
        let mut moves = row![].spacing(2);
        if !favourite {
            moves = moves
                .push(icon_button(
                    ctx,
                    inks,
                    Icon::ChevronUp,
                    "Move up",
                    (index > 0)
                        .then(|| edit(BoardEdit::Move(title.into(), game.id.clone(), true)))
                        .flatten(),
                ))
                .push(icon_button(
                    ctx,
                    inks,
                    Icon::ChevronDown,
                    "Move down",
                    (index < last)
                        .then(|| edit(BoardEdit::Move(title.into(), game.id.clone(), false)))
                        .flatten(),
                ));
        }
        moves = moves.push(icon_button(
            ctx,
            inks,
            Icon::X,
            "Take off",
            edit(BoardEdit::Remove(title.into(), game.id.clone())),
        ));
        card = card.push(
            row![
                cover(ctx, editor, game, inks, Size::new(36.0, 48.0)),
                text(game.name.as_str())
                    .size(14)
                    .font(MEDIUM)
                    .color(inks.ink)
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill),
                moves,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        if favourite {
            card = card.push(
                form::field(
                    ctx.look.theme,
                    COMMENT,
                    "Why you love it (optional)",
                    game.comment.as_deref().unwrap_or_default(),
                )
                .size(13)
                .padding(7)
                .on_input(|comment| message(Event::Board(BoardEdit::Comment(comment)))),
            );
        }
    }
    let full = !favourite && widget.games.len() >= most;
    if editor.adding.as_deref() == Some(title) {
        card = card.push(search(ctx, editor, core, widget, inks));
    } else if !full {
        let label = if favourite && !widget.games.is_empty() {
            "Change game"
        } else {
            "Add a game"
        };
        card = card.push(pill(
            ctx,
            inks,
            Icon::Plus,
            label,
            message(Event::Adding(Some(title.to_owned()))),
        ));
    }
    container(card)
        .padding(12)
        .width(Length::Fill)
        .style({
            let tile = inks.tile;
            move |_| rounded(tile, 12)
        })
        .into()
}

fn search<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    widget: &'a ProfileWidget,
    inks: &Inks,
) -> Element<'a, Message> {
    let title = widget.title.as_str();
    let field = form::field(
        ctx.look.theme,
        GAME_SEARCH,
        "Search for a game",
        &editor.game_text,
    )
    .size(13)
    .padding(7)
    .on_input(|query| message(Event::GameText(query)));
    let mut found = column![].spacing(2);
    let query = editor.game_text.trim();
    if query.chars().count() < 2 {
        found = found.push(text("Type a game's name.").size(12).color(inks.ink3));
    } else if core.game_query != query {
        found = found.push(text("Searching...").size(12).color(inks.ink3));
    } else if core.games_found.is_empty() {
        found = found.push(
            text("No games found. Kairo searches the games Discord can detect.")
                .size(12)
                .color(inks.ink3),
        );
    }
    if core.game_query == query {
        for game in &core.games_found {
            let listed = widget.games.iter().any(|known| known.id == game.id);
            let face = row![
                cover(ctx, editor, game, inks, Size::new(30.0, 40.0)),
                text(game.name.as_str())
                    .size(13)
                    .color(if listed { inks.ink3 } else { inks.ink })
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            let mut entry = button(face)
                .padding([3, 6])
                .width(Length::Fill)
                .style(controls::lit_style(None, inks.hover, 6.0));
            if !listed {
                entry = entry.on_press(message(Event::Board(BoardEdit::Add(
                    title.to_owned(),
                    game.clone(),
                ))));
            }
            found = found.push(entry);
        }
    }
    column![
        row![
            field.width(Length::Fill),
            icon_button(
                ctx,
                inks,
                Icon::X,
                "Close",
                Some(message(Event::Adding(None)))
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        found,
    ]
    .spacing(6)
    .into()
}

fn cover<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    game: &'a ProfileGame,
    inks: &Inks,
    size: Size,
) -> Element<'a, Message> {
    let picture = game.icon.as_deref().and_then(|url| {
        crate::profile::profile_picture(
            ctx,
            &editor.shown,
            url,
            (size.width * 2.0) as u32,
            (size.height * 2.0) as u32,
            true,
        )
    });
    match picture {
        Some(picture) => Pic::new(picture, size).radius(4.0).into(),
        None => container(Space::new())
            .width(size.width)
            .height(size.height)
            .style({
                let well = inks.field;
                move |_| rounded(well, 4)
            })
            .into(),
    }
}

fn icon_button<'a>(
    ctx: crate::ctx::Ctx<'a>,
    inks: &Inks,
    icon: Icon,
    tip: &'static str,
    press: Option<Message>,
) -> Element<'a, Message> {
    let ink = if press.is_some() {
        inks.ink2
    } else {
        faded(inks.ink3, 0.4)
    };
    let face = button(container(ctx.look.glyph(icon, 16, ink)).center(28))
        .padding(0)
        .on_press_maybe(press)
        .style(controls::lit_style(None, inks.hover, 6.0));
    iced::widget::tooltip(
        face,
        controls::tip(ctx.look.theme, tip),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

fn pill<'a>(
    ctx: crate::ctx::Ctx<'a>,
    inks: &Inks,
    icon: Icon,
    label: &'a str,
    press: Message,
) -> Element<'a, Message> {
    let fill = inks.field;
    button(
        row![
            ctx.look.glyph(icon, 14, inks.ink2),
            text(label).size(13).font(MEDIUM).color(inks.ink),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .on_press(press)
    .style(controls::lit_style(Some(fill), inks.hover, 8.0))
    .into()
}
