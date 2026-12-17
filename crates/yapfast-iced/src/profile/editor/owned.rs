//! Kairo: what this account owns from Discord's shop, worn from the
//! editor's tiles: a decoration, a profile effect or a nameplate, chosen in
//! a list under its tile and saved with the rest.

use iced::{
    Alignment, Element, Length, Point,
    widget::{Space, button, column, container, opaque, row, text},
};
use yapfast_core::{
    application::ProfileEditor,
    chat::{Collectible, Owned},
};

use crate::widgets::scroll_view;
use crate::{
    app::Message,
    controls,
    pictures::Icon,
    popover::{Popover, Side, Width},
    style::{faded, rounded, scrollbar},
    widgets::Pic,
};

use super::{Editor, Event, Pop, SHOP, message};

/// The tile's pop for each kind.
pub(super) fn pop(kind: Collectible) -> Pop {
    match kind {
        Collectible::Decoration => Pop::Decoration,
        Collectible::Effect => Pop::Effect,
        Collectible::Nameplate => Pop::Nameplate,
    }
}

/// The SKU worn now, as chosen or as the profile has it: none for none.
pub(super) fn worn(core: &ProfileEditor, shown: &str, kind: Collectible) -> Option<String> {
    match core.chosen.get(kind) {
        Some(chosen) => chosen.clone(),
        None => (!shown.is_empty()).then(|| shown.to_owned()),
    }
}

/// The SKU in a shop picture's address, `.../collectibles-shop/{sku}/...`.
pub(super) fn sku_of(address: &str) -> Option<&str> {
    address
        .split("/collectibles-shop/")
        .nth(1)?
        .split('/')
        .next()
        .filter(|sku| !sku.is_empty())
}

/// The picture of an owned SKU, for the preview.
pub(super) fn picture_of(core: &ProfileEditor, sku: &str) -> Option<String> {
    let Owned::Loaded(items) = &core.owned else {
        return None;
    };
    items
        .iter()
        .find(|item| item.sku == sku)
        .and_then(|item| item.picture.clone())
}

/// The pictures of what the open list shows.
pub(super) fn pictures(editor: &Editor, core: &ProfileEditor) -> Vec<String> {
    let Owned::Loaded(items) = &core.owned else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| editor.pop == Some(pop(item.kind)))
        .filter_map(|item| item.picture.clone())
        .collect()
}

/// A tile that opens the list of its kind under it.
pub(super) fn picker<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    kind: Collectible,
    worn_sku: Option<String>,
    tile: Element<'a, Message>,
) -> Element<'a, Message> {
    let list = (editor.pop == Some(pop(kind))).then(|| list(ctx, editor, core, kind, worn_sku));
    Popover::new(tile, list, Side::Below)
        .width(Width::Own(300.0))
        .gap(4.0)
        .outside(message(Event::Pop(None)))
        .into()
}

fn list<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    kind: Collectible,
    worn_sku: Option<String>,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let (title, none) = match kind {
        Collectible::Decoration => ("Avatar Decoration", "No decoration"),
        Collectible::Effect => ("Profile Effect", "No effect"),
        Collectible::Nameplate => ("Nameplate", "No nameplate"),
    };
    let tick = |on: bool| -> Element<'a, Message> {
        if on {
            ctx.look.glyph(Icon::Check, 16, theme.accent_text()).into()
        } else {
            Space::new().width(16).height(16).into()
        }
    };
    let entry = |face: Element<'a, Message>, name: &str, on: bool, press: Message| {
        button(
            row![
                face,
                text(name.to_owned())
                    .size(14)
                    .color(theme.text)
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill),
                tick(on),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .width(Length::Fill)
        .on_press(press)
        .style(controls::lit_style(None, theme.hover, 6.0))
    };
    let blank = || -> Element<'a, Message> {
        container(ctx.look.glyph(Icon::Ban, 18, theme.muted))
            .center(44)
            .style({
                let well = faded(theme.text, 0.06);
                move |_| rounded(well, 8)
            })
            .into()
    };
    let mut rows = column![entry(
        blank(),
        none,
        worn_sku.is_none(),
        message(Event::Wear(kind, String::new())),
    )]
    .spacing(2);
    match &core.owned {
        Owned::Loaded(items) => {
            let mut any = false;
            for item in items.iter().filter(|item| item.kind == kind) {
                any = true;
                let still = item.picture.as_deref().and_then(|url| {
                    crate::profile::profile_picture(ctx, &editor.shown, url, 88, 88, false)
                });
                let face: Element<'a, Message> = match still {
                    Some(still) => container(Pic::square(still, 44.0).radius(8.0))
                        .center(44)
                        .into(),
                    None => blank(),
                };
                rows = rows.push(entry(
                    face,
                    &item.name,
                    worn_sku.as_deref() == Some(item.sku.as_str()),
                    message(Event::Wear(kind, item.sku.clone())),
                ));
            }
            if !any {
                rows = rows.push(note(ctx, "You don't own any yet."));
            }
        }
        Owned::Failed => {
            rows = rows.push(note(
                ctx,
                "Discord didn't send what you own. Open this again to retry.",
            ));
        }
        Owned::Unasked | Owned::Loading => rows = rows.push(note(ctx, "Loading what you own...")),
    }
    let shop = button(text("Get more in the Shop").size(13).color(theme.link))
        .padding([6, 8])
        .on_press(Message::Link(SHOP.into(), Point::ORIGIN))
        .style(controls::lit_style(None, theme.hover, 6.0));
    let panel = container(
        column![
            text(title)
                .size(13)
                .font(crate::fonts::SEMIBOLD)
                .color(theme.muted),
            scroll_view(rows)
                .height(Length::Shrink)
                .style(scrollbar(theme)),
            shop,
        ]
        .spacing(6),
    )
    .padding(8)
    .max_height(380)
    .width(Length::Fill)
    .style(controls::menu_panel(theme));
    opaque(controls::themed_outline(
        panel,
        theme,
        "menu",
        theme.menu_line,
        1.0,
        8.0,
    ))
}

fn note<'a>(ctx: crate::ctx::Ctx<'a>, words: &'a str) -> Element<'a, Message> {
    container(text(words).size(13).color(ctx.look.theme.muted))
        .padding([8, 8])
        .into()
}
