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
        crate::signin::verify_banner(ctx),
        crate::onboarding::banner(ctx),
        notice_banner(ctx),
    ]
    .into_iter()
    .flatten()
    // Whole pixels tall, so what's under them (a call's tiles) stays on
    // the pixel grid.
    .map(|banner| crate::widgets::Whole::new(banner).into())
}

/// That the GPU failed to start, so Yapfast draws on the CPU, until
/// dismissed.
pub fn gpu_banner<'a>(ctx: crate::ctx::Ctx<'a>) -> Option<Element<'a, Message>> {
    ctx.gpu_notice.then(|| {
        banner(
            ctx,
            crate::graphics::NOTICE,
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
            text("Local preview: sample data. Nothing leaves this computer.")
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
    let raised = banner_ground(ctx);
    let note = container(
        row![
            ctx.look.glyph(Icon::TriangleAlert, 18, theme.accent),
            text(words).size(15).color(theme.text).width(Length::Fill),
            action(theme, "Dismiss", Kind::Ghost, Some(dismissed)).small(),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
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
    note.into()
}

/// A banner's ground: the raised paint, a theme's gradient included, as
/// Slint's `Banner` (`Theme.raised-fill`).
fn banner_ground(ctx: crate::ctx::Ctx<'_>) -> iced::Background {
    ctx.look.theme.surface_paint("raised")
}
