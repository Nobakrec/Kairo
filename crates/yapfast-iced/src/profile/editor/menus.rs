//! The editor's menus: a picture's (change, remove), the server tag's
//! picker and its list, and the pencil that opens them.

use crate::widgets::scroll_view;
use iced::{
    Alignment, Color, Element, Length, Padding,
    widget::{Space, button, column, container, opaque, row, text},
};
use yapfast_core::{application::ProfileEditor, chat::ProfilePicture, i18n::tr};

use crate::{
    app::Message,
    controls::{self, Check, Item, Light},
    form,
    pictures::Icon,
    popover::{Popover, Side, Width},
    style::{faded, rounded, scrollbar},
};

use super::{Editor, Event, Pop, TAG_SEARCH, message, server_id};

/// A menu row.
pub(super) fn item<'a>(
    label: std::borrow::Cow<'a, str>,
    icon: Option<Icon>,
    danger: bool,
) -> Item<'a> {
    Item {
        label,
        icon,
        danger,
        slot: false,
        disabled: false,
        subtitle: None,
        check: Check::None,
    }
}

/// A picture's menu, Change and Remove (Reset in a server), under it.
pub(super) fn picture_menu<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    core: &'a ProfileEditor,
    kind: ProfilePicture,
    base: Element<'a, Message>,
) -> Element<'a, Message> {
    let pop = match kind {
        ProfilePicture::Avatar => Pop::Avatar,
        ProfilePicture::Banner => Pop::Banner,
    };
    let main = core.main();
    let (change, reset) = match (kind, main) {
        (ProfilePicture::Avatar, true) => (tr("Change Avatar"), tr("Remove Avatar")),
        (ProfilePicture::Avatar, false) => (tr("Change Avatar"), tr("Reset Avatar")),
        (ProfilePicture::Banner, true) => (tr("Change Banner"), tr("Remove Banner")),
        (ProfilePicture::Banner, false) => (tr("Change Banner"), tr("Reset Banner")),
    };
    let list = (editor.pop == Some(pop)).then(|| {
        menu_list(
            ctx,
            vec![
                (
                    item(change.into(), Some(Icon::Image), false),
                    message(Event::Pick(kind)),
                ),
                (
                    item(reset.into(), Some(Icon::X), true),
                    message(Event::Reset(kind)),
                ),
            ],
        )
    });
    let popover = Popover::new(base, list, Side::Below)
        .width(Width::Own(180.0))
        .gap(4.0)
        .outside(message(Event::Pop(None)));
    if kind == ProfilePicture::Banner {
        popover.right().into()
    } else {
        popover.into()
    }
}

/// A menu's rows in its panel.
pub(super) fn menu_list<'a>(
    ctx: crate::ctx::Ctx<'a>,
    rows: Vec<(Item<'a>, Message)>,
) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    for (entry, pressed) in rows {
        list = list.push(ctx.look.menu_item(entry, Light::Pointer, pressed));
    }
    let panel = container(list)
        .padding(6)
        .width(Length::Fill)
        .style(controls::menu_panel(ctx.look.theme));
    opaque(controls::themed_outline(
        panel,
        ctx.look.theme,
        "menu",
        ctx.look.theme.menu_line,
        1.0,
        8.0,
    ))
}

/// The pencil, or the lock where Nitro is wanted, on a dark disc.
pub(super) fn edit_badge<'a>(ctx: crate::ctx::Ctx<'a>, locked: bool) -> Element<'a, Message> {
    let icon = if locked { Icon::Lock } else { Icon::Pencil };
    container(ctx.look.glyph(icon, 16, Color::WHITE))
        .center(32)
        .style(|_| {
            rounded(
                Color {
                    a: 0.7,
                    ..Color::BLACK
                },
                16,
            )
        })
        .into()
}

/// The server tag worn, which opens the servers whose tags can be.
pub(super) fn tag_picker<'a>(
    ctx: crate::ctx::Ctx<'a>,
    editor: &'a Editor,
    inks: &crate::profile::look::Inks,
) -> Element<'a, Message> {
    let state = ctx.state;
    let profile = editor.shown.look.profile();
    let tag = state.cosmetics.tag(profile.tag.as_ref());
    let ink2 = inks.ink2;
    let mut face = row![].spacing(5).align_y(Alignment::Center);
    face = match tag {
        Some(tag) => face.push(ctx.tag_chip(
            &tag.text,
            tag.badge.as_deref(),
            crate::looks::Chip {
                size: 12.0,
                font: crate::fonts::REGULAR,
                height: 20.0,
                pad: 0.0,
                radius: 0.0,
                fill: Color::TRANSPARENT,
                ink: inks.ink,
            },
            1.0,
        )),
        None => face.push(
            text(tr("Server Tag"))
                .size(12)
                .color(ink2)
                .font(iced::Font {
                    style: iced::font::Style::Italic,
                    ..iced::Font::default()
                }),
        ),
    };
    face = face.push(ctx.look.glyph(Icon::ChevronDown, 14, ink2));
    let ink = inks.ink;
    let chip = button(
        container(face)
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    .padding(Padding {
        left: 7.0,
        right: 10.0,
        top: 0.0,
        bottom: 0.0,
    })
    .height(24)
    .on_press(message(Event::Pop(Some(Pop::Tag))))
    .style(controls::lit_style(
        Some(faded(ink, 0.07)),
        faded(ink, 0.12),
        7.0,
    ));
    let list = (editor.pop == Some(Pop::Tag)).then(|| tag_list(ctx, editor));
    Popover::new(chip, list, Side::Below)
        .width(Width::Own(300.0))
        .gap(4.0)
        .outside(message(Event::Pop(None)))
        .into()
}

/// The servers whose tags can be worn, found by name or tag, under No
/// Server Tag: each its tag as profiles show it, badge and all, and the
/// server's name after it, with a tick on the one worn or chosen.
pub(super) fn tag_list<'a>(ctx: crate::ctx::Ctx<'a>, editor: &'a Editor) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let state = ctx.state;
    // The one chosen here, or else the one the profile wears now.
    let worn = editor
        .shown
        .look
        .profile()
        .tag
        .as_ref()
        .and_then(|tag| tag.guild)
        .map(|guild| guild.to_string());
    let chosen = match state
        .profile_editor
        .as_ref()
        .and_then(|core| core.chosen_tag.clone())
    {
        Some(chosen) => chosen,
        None => worn,
    };
    let query = editor.tag_query.trim().to_lowercase();
    let tick = |on: bool| -> Element<'a, Message> {
        if on {
            ctx.look.glyph(Icon::Check, 16, theme.accent_text()).into()
        } else {
            Space::new().width(16).height(16).into()
        }
    };
    let entry = |face: Element<'a, Message>, on: bool, press: Message| {
        button(
            row![face, tick(on)]
                .spacing(8)
                .height(32)
                .align_y(Alignment::Center),
        )
        .padding([0, 8])
        .width(Length::Fill)
        .on_press(press)
        .style(controls::lit_style(None, theme.hover, 4.0))
    };
    let mut rows = column![entry(
        text("No Server Tag")
            .size(14)
            .color(theme.text)
            .width(Length::Fill)
            .into(),
        chosen.is_none(),
        message(Event::Tag(String::new())),
    )]
    .spacing(2);
    for server in &state.servers {
        let Some(tag) = &server.tag else {
            continue;
        };
        if !query.is_empty()
            && !server.name.to_lowercase().contains(&query)
            && !tag.text.to_lowercase().contains(&query)
        {
            continue;
        }
        let id = server_id(&server.id);
        let chip = ctx.tag_chip(
            &tag.text,
            tag.badge.as_deref(),
            crate::looks::Chip {
                size: 12.0,
                font: crate::fonts::SEMIBOLD,
                height: 20.0,
                pad: 6.0,
                radius: 4.0,
                fill: faded(theme.text, 0.08),
                ink: theme.text,
            },
            1.0,
        );
        let name = container(
            text(server.name.as_str())
                .size(13)
                .color(theme.muted)
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fill)
        .clip(true);
        rows = rows.push(entry(
            row![chip, name]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .into(),
            chosen.as_deref() == Some(id),
            message(Event::Tag(id.to_owned())),
        ));
    }
    let panel = container(
        column![
            form::field(theme, TAG_SEARCH, tr("Search"), &editor.tag_query)
                .size(13)
                .padding(7)
                .on_input(|query| message(Event::TagQuery(query))),
            scroll_view(rows)
                .height(Length::Shrink)
                .style(scrollbar(theme)),
        ]
        .spacing(6),
    )
    .padding(8)
    .max_height(290)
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
