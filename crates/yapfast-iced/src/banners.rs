//! The lines across the top of the conversation: the preview's note that
//! its data is sample data, and what the core says needs saying
//! (`AppState::notice`), until dismissed.

use iced::{
    Alignment, Element, Length,
    widget::{container, row, text},
};
use yapfast_core::application::Action;

use crate::{
    app::{App, Message},
    controls::{Kind, action},
    fonts::MEDIUM,
    pictures::Icon,
};
use yapfast_core::i18n::tr;

pub fn dismiss_notice(app: &mut App) -> iced::Task<Message> {
    app.client.dispatch(Action::DismissNotice);
    app.sync()
}

/// The preview's note, that the GPU failed to start, Matrix's verification
/// and the core's notice, stacked over the conversation or the call.
pub fn view<'a>(ctx: crate::ctx::Ctx<'a>) -> impl Iterator<Item = Element<'a, Message>> {
    [
        update_banner(ctx),
        preview_banner(ctx),
        gpu_banner(ctx),
        theme_banner(ctx),
        discord_stopped(ctx),
        crate::signin::verify_banner(ctx),
        crate::onboarding::banner(ctx),
        notice_banner(ctx),
    ]
    .into_iter()
    .flatten()
    .chain(crate::games::bars(ctx))
    .chain(plugin_strips(ctx))
    // Whole pixels tall, so what's under them (a call's tiles) stays on
    // the pixel grid.
    .map(|banner| crate::widgets::Whole::new(banner).into())
}

/// What plugins say over the conversation (their notices and toasts) and
/// Yapfast's warning about a plugin and Discord's limits, as the strips
/// Yapfast's own notices are.
#[cfg(feature = "plugins")]
fn plugin_strips<'a>(ctx: crate::ctx::Ctx<'a>) -> Vec<Element<'a, Message>> {
    crate::plugin_slots::strips(ctx)
}

#[cfg(not(feature = "plugins"))]
fn plugin_strips<'a>(_: crate::ctx::Ctx<'a>) -> Vec<Element<'a, Message>> {
    Vec::new()
}

/// That the GPU failed to start, so Yapfast draws on the CPU, until
/// dismissed.
pub fn gpu_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    ctx.gpu_notice.then(|| {
        banner(
            ctx,
            tr(crate::graphics::NOTICE),
            Message::Shell(crate::shell::Event::DismissGpuNotice),
        )
    })
}

/// A newer Kairo: Update installs it and restarts, What's new opens its
/// release page, Later hides the banner until the next start. While it
/// downloads, how far; if it failed, why, with Try again.
pub fn update_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    use crate::updates::Event;
    let found = crate::updates::banner(ctx.layout)?;
    let theme = ctx.look.theme;
    let shown = &found.shown;
    let send = |event: Event| Some(Message::Updates(event));
    let (words, buttons): (String, Vec<Element<'a, Message>>) = if shown.installing {
        let percent = if shown.install_progress >= 0.0 {
            format!(" ({:.0}%)", shown.install_progress.clamp(0.0, 1.0) * 100.0)
        } else {
            String::new()
        };
        let mut buttons = Vec::new();
        if shown.can_cancel {
            buttons.push(
                action(theme, "Cancel", Kind::Ghost, send(Event::Cancel))
                    .small()
                    .into(),
            );
        }
        (
            format!(
                "Updating to Kairo {}: {}{percent}",
                found.tag, shown.install_text
            ),
            buttons,
        )
    } else if !shown.install_error.is_empty() {
        (
            format!(
                "Kairo {} didn't install: {}",
                found.tag, shown.install_error
            ),
            vec![
                action(theme, "Try again", Kind::Plain, send(Event::Install))
                    .small()
                    .into(),
                action(theme, "Later", Kind::Ghost, send(Event::Later))
                    .small()
                    .into(),
            ],
        )
    } else if shown.can_install {
        (
            format!("Kairo {} is available.", found.tag),
            vec![
                action(theme, "Update", Kind::Primary, send(Event::Install))
                    .small()
                    .into(),
                action(theme, "What's new", Kind::Ghost, send(Event::View))
                    .small()
                    .into(),
                action(theme, "Later", Kind::Ghost, send(Event::Later))
                    .small()
                    .into(),
            ],
        )
    } else {
        // This copy can't replace itself (unpacked by hand, say): the page.
        (
            format!("Kairo {} is available. {}", found.tag, shown.install_note),
            vec![
                action(theme, "Download", Kind::Plain, send(Event::View))
                    .small()
                    .into(),
                action(theme, "Later", Kind::Ghost, send(Event::Later))
                    .small()
                    .into(),
            ],
        )
    };
    let mut line = row![
        ctx.look.glyph(Icon::Download, 18, theme.accent),
        text(words).size(15).color(theme.text).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    for button in buttons {
        line = line.push(button);
    }
    let raised = banner_ground(ctx);
    let note = container(line)
        .padding(iced::Padding {
            top: 6.0,
            bottom: 6.0,
            left: 16.0,
            right: 8.0,
        })
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(raised),
            ..Default::default()
        });
    Some(note.into())
}

/// What a theme turned off by the safety net says (`theme_guard`): the last
/// start with it never finished, so this one opened with the default look
/// rather than not at all.
pub const THEME_NOTICE: &str = "The last start with your theme didn't finish, so Kairo turned the theme off to open safely. You can turn it back on in Settings → Appearance.";

/// That the theme was turned off to open safely, until dismissed.
pub fn theme_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    ctx.theme_notice.then(|| {
        banner(
            ctx,
            THEME_NOTICE,
            Message::Shell(crate::shell::Event::DismissThemeNotice),
        )
    })
}

/// A stopped connection needs attention even on Friends or before the
/// first channel loads, when there is no composer to explain the problem.
pub fn discord_stopped<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    let stopped = ctx.state.discord_stopped.as_ref()?;
    if ctx
        .state
        .selected_room()
        .is_some_and(|room| room.network != yapfast_core::network::Network::Discord)
    {
        return None;
    }
    let theme = ctx.look.theme;
    let relink = stopped.relink.then(|| {
        action(
            theme,
            tr("Link again"),
            Kind::Primary,
            Some(Message::Accounts(crate::accounts::Event::Relink)),
        )
        .small()
        .into()
    });
    Some(strip(
        ctx,
        Some(
            ctx.look
                .glyph(Icon::TriangleAlert, LEAD, theme.accent)
                .into(),
        ),
        text(&stopped.reason)
            .size(15)
            .color(theme.text)
            .width(Length::Fill)
            .into(),
        relink,
    ))
}

/// The core's notice, while there's one.
pub fn notice_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    let notice = ctx.state.notice.as_deref()?;
    Some(banner(ctx, notice, Message::DismissNotice))
}

/// The preview's note, which stays.
pub fn preview_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    if !ctx.state.preview {
        return None;
    }
    let theme = ctx.look.theme;
    let raised = banner_ground(ctx);
    let note = container(
        row![
            ctx.look.glyph(Icon::TriangleAlert, 16, theme.accent),
            text(tr(
                "Local preview: sample data. Nothing leaves this computer."
            ))
            .size(14)
            .font(MEDIUM)
            .color(theme.secondary)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([7, 16])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(raised),
        ..Default::default()
    });
    Some(note.into())
}

/// A notice with its Dismiss button (`dismissed`).
pub fn banner<'a>(
    ctx: crate::ctx::Ctx<'a>,
    words: &'a str,
    dismissed: Message,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    strip(
        ctx,
        Some(
            ctx.look
                .glyph(Icon::TriangleAlert, LEAD, theme.accent)
                .into(),
        ),
        text(words)
            .size(15)
            .color(theme.text)
            .width(Length::Fill)
            .into(),
        [action(theme, tr("Dismiss"), Kind::Ghost, Some(dismissed))
            .small()
            .into()],
    )
}

/// How large a strip's leading icon is.
pub const LEAD: u32 = 18;

/// A line across the top of the conversation, as every notice there is
/// drawn: its icon (`lead`, none when the body starts with a picture of its
/// own), what it says taking the room there is, and its buttons at the end
/// (Dismiss last), on the raised ground, no frame. A plugin's toasts and
/// notices are drawn with it too, so they read as Yapfast's own notices do.
pub fn strip<'a>(
    ctx: crate::ctx::Ctx<'a>,
    lead: Option<Element<'a, Message>>,
    body: Element<'a, Message>,
    ends: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    stack(ctx, lead, body, None, ends)
}

/// [`strip`] over several lines: `body` is the first, with the icon before
/// it and the buttons at its end, and `below` the lines after it, under the
/// first line's words, so the buttons answer the first line and not the
/// middle of the stack.
pub fn stack<'a>(
    ctx: crate::ctx::Ctx<'a>,
    lead: Option<Element<'a, Message>>,
    body: Element<'a, Message>,
    below: Option<Element<'a, Message>>,
    ends: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    let raised = banner_ground(ctx);
    let indent = if lead.is_some() {
        LEAD as f32 + SPACING
    } else {
        0.0
    };
    let mut line = row![].spacing(SPACING).align_y(Alignment::Center);
    if let Some(lead) = lead {
        line = line.push(lead);
    }
    line = line.push(container(body).width(Length::Fill));
    for end in ends {
        line = line.push(end);
    }
    let lines: Element<'a, Message> = match below {
        Some(below) => iced::widget::column![
            line,
            container(below).padding(iced::Padding {
                left: indent,
                right: 8.0,
                ..iced::Padding::ZERO
            }),
        ]
        .spacing(4)
        .into(),
        None => line.into(),
    };
    container(lines)
        .padding(iced::Padding {
            top: 6.0,
            bottom: 6.0,
            left: 16.0,
            right: 8.0,
        })
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(raised),
            ..Default::default()
        })
        .into()
}

/// How far apart a strip's icon, words and buttons are.
const SPACING: f32 = 12.0;

/// A banner's ground: the raised paint, a theme's gradient included, as
/// Slint's `Banner` (`Theme.raised-fill`).
fn banner_ground(ctx: crate::ctx::Ctx<'_>) -> iced::Background {
    ctx.look.theme.surface_paint("raised")
}
