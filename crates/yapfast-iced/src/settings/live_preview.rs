//! Kairo's live window on Appearance: a small Kairo with made-up servers,
//! channels, messages and members, drawn in a theme's colours. Every part
//! is a button: a click opens that part's colour, in the colour editor on
//! a copy of the theme (`appearance::Event::PreviewPick`), and the window
//! repaints as the colour changes.

use iced::{
    Alignment, Border, Color, Element, Length,
    widget::{Space, button, column, container, row, text},
};
use yapfast_core::theme as palette;

use super::appearance::{Event, theme_message};
use crate::{app::Message, fonts::BOLD, themes::color};

/// The window's height on the page.
const HEIGHT: f32 = 300.0;

/// A part of the window, the colour it shows by its token, as the colour
/// editor lists it.
fn part<'a>(
    content: impl Into<Element<'a, Message>>,
    token: &'static str,
    ground: Option<Color>,
    selected: Option<&str>,
    outline: Color,
) -> button::Button<'a, Message> {
    let chosen = selected == Some(token);
    button(content)
        .padding(0)
        .on_press(theme_message(Event::PreviewPick(token)))
        .style(move |_, status| {
            let lit = chosen || matches!(status, button::Status::Hovered);
            button::Style {
                background: ground.map(Into::into),
                border: Border {
                    color: outline,
                    width: if lit { 2.0 } else { 0.0 },
                    radius: 4.0.into(),
                },
                ..Default::default()
            }
        })
}

/// Words in a colour, a button of their own.
fn words<'a>(
    label: &'a str,
    size: u16,
    token: &'static str,
    ink: Color,
    selected: Option<&str>,
    outline: Color,
) -> Element<'a, Message> {
    part(
        text(label).size(f32::from(size)).color(ink),
        token,
        None,
        selected,
        outline,
    )
    .padding([1, 3])
    .into()
}

/// A round blob: a server's icon or an avatar.
fn dot<'a>(
    side: f32,
    fill: Color,
    token: &'static str,
    selected: Option<&str>,
    outline: Color,
) -> Element<'a, Message> {
    part(
        container(Space::new())
            .width(side)
            .height(side)
            .style(move |_| crate::style::rounded(fill, side / 2.0)),
        token,
        None,
        selected,
        outline,
    )
    .into()
}

/// The whole window in `palette`'s colours, `selected` ringed.
pub fn window<'a>(palette: &palette::Theme, selected: Option<&'a str>) -> Element<'a, Message> {
    let c = |colour| color(colour);
    let (ink, secondary, muted, faint) = (
        c(palette.text),
        c(palette.secondary),
        c(palette.muted),
        c(palette.faint),
    );
    let (accent, on_accent, link, live) = (
        c(palette.accent),
        c(palette.on_accent),
        c(palette.link),
        c(palette.live),
    );
    // The ring round what's pointed at reads on any ground.
    let outline = if palette.dark {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let sel = selected;
    let say = |label, size, token, colour| words(label, size, token, colour, sel, outline);

    // The server list: home, a line, three servers.
    let home = part(
        container(text("K").size(16).font(BOLD).color(on_accent))
            .center_x(36)
            .center_y(36)
            .style(move |_| crate::style::rounded(accent, 12.0)),
        "accent",
        None,
        sel,
        outline,
    );
    let mut servers = column![
        home,
        container(Space::new()).width(28).height(1).style({
            let line = c(palette.line);
            move |_| crate::style::fill(line)
        })
    ]
    .spacing(8)
    .align_x(Alignment::Center);
    for _ in 0..3 {
        servers = servers.push(dot(36.0, c(palette.raised), "raised", sel, outline));
    }
    let rail = part(
        container(servers.padding([10, 0])).width(56).height(HEIGHT),
        "rail",
        Some(c(palette.rail)),
        sel,
        outline,
    );

    // The channel list: a server's name, the open channel, others.
    let open_channel = part(
        container(text("# general").size(13).color(ink))
            .padding([4, 8])
            .width(Length::Fill),
        "active",
        Some(c(palette.active)),
        sel,
        outline,
    );
    let channels = column![
        say("Example Server", 14, "text", ink),
        Space::new().height(6),
        open_channel,
        say("# memes", 13, "muted", muted),
        say("# art", 13, "muted", muted),
        say("VOICE", 11, "faint", faint),
        say("🔊 Lounge", 13, "muted", muted),
    ]
    .spacing(4)
    .padding(10);
    let sidebar = part(
        container(channels).width(170).height(HEIGHT),
        "sidebar",
        Some(c(palette.sidebar)),
        sel,
        outline,
    );

    // The conversation: its header, two messages, the box to write in.
    let message = |name, name_colour, name_token, body: Element<'a, Message>| {
        row![
            dot(32.0, c(palette.avatar), "avatar", sel, outline),
            column![
                row![
                    say(name, 14, name_token, name_colour),
                    say("Today at 3:31 AM", 11, "faint", faint),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                body,
            ]
            .spacing(2),
        ]
        .spacing(10)
    };
    let mention = part(
        container(text("@you").size(13).color(accent)).padding([0, 4]),
        "accent-soft",
        Some(c(palette.accent_soft)),
        sel,
        outline,
    );
    let first = message(
        "Sam",
        ink,
        "text",
        row![
            say(
                "Click any part of this window to change its colour,",
                13,
                "secondary",
                secondary
            ),
            mention,
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into(),
    );
    let second = message(
        "Alex",
        live,
        "live",
        row![
            say("like this link:", 13, "secondary", secondary),
            say("kairo.app/themes", 13, "link", link),
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into(),
    );
    let composer = part(
        container(text("Message #general").size(13).color(muted))
            .padding([10, 12])
            .width(Length::Fill),
        "field",
        Some(c(palette.field)),
        sel,
        outline,
    );
    let header = column![
        say("# general", 15, "text", ink),
        container(Space::new())
            .width(Length::Fill)
            .height(1)
            .style({
                let line = c(palette.line);
                move |_| crate::style::fill(line)
            }),
    ]
    .spacing(6);
    let conversation = column![
        header,
        first,
        second,
        Space::new().height(Length::Fill),
        composer,
    ]
    .spacing(14)
    .padding(12);
    let chat = part(
        container(conversation).width(Length::Fill).height(HEIGHT),
        "chat",
        Some(c(palette.chat)),
        sel,
        outline,
    );

    // The members: who's online.
    let member = |name, token, colour| {
        row![
            dot(24.0, c(palette.avatar), "avatar", sel, outline),
            say(name, 13, token, colour),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
    };
    let members = column![
        say("ONLINE — 2", 11, "muted", muted),
        member("Sam", "secondary", secondary),
        member("Alex", "live", live),
    ]
    .spacing(8)
    .padding(10);
    let panel = part(
        container(members).width(150).height(HEIGHT),
        "panel",
        Some(c(palette.panel)),
        sel,
        outline,
    );

    container(row![rail, sidebar, chat, panel])
        .width(Length::Fill)
        .height(HEIGHT)
        .clip(true)
        .style(|_| iced::widget::container::Style {
            border: crate::style::round(8),
            ..Default::default()
        })
        .into()
}
