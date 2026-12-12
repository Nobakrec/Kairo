//! About: the build, its updates, its log and Kairo's links.

use iced::{
    Element,
    widget::{column, row, text},
};

use super::{AccountEvent, Pref, account_message, pref};
use crate::settings::{Card, Event, Key, Page, build_tint};
use crate::{
    app::Message,
    controls::{Kind, action},
    fonts::BOLD,
    form,
    pictures::Icon,
};

/// About's links.
pub(super) const WEBSITE: &str = "https://yapfast.com";

pub(super) const GITHUB: &str = "https://github.com/Nobakrec/Kairo";

/// Kairo's releases, every version's notes.
pub(super) const RELEASES: &str = "https://github.com/Nobakrec/Kairo/releases";

pub(super) const DISCORD: &str = "https://yapfast.com/discord-invite";

impl<'a> Page<'a> {
    pub(in crate::settings) fn about_page(self) -> Element<'a, Message> {
        let settings = self.s;
        let theme = self.cx.look.theme;
        let build = self.cx.build;
        let prefs = &self.cx.layout.prefs;
        let mut channel = row![
            text(build.channel.as_str())
                .size(13)
                .font(BOLD)
                .color(build_tint(theme, build.tone))
        ];
        if !build.details.is_empty() {
            channel = channel.push(
                text(format!(" · {}", build.details))
                    .size(13)
                    .color(theme.muted)
                    .wrapping(text::Wrapping::None),
            );
        }
        let card = form::card(
            theme,
            form::beside(
                column![
                    text(build.headline.as_str())
                        .size(20)
                        .font(BOLD)
                        .color(theme.text)
                        .wrapping(text::Wrapping::None),
                    channel
                ]
                .spacing(4),
                action(
                    theme,
                    if settings.copied {
                        "Copied"
                    } else {
                        "Copy version"
                    },
                    Kind::Plain,
                    Some(crate::app::settings(Event::CopyVersion)),
                ),
            ),
        );
        let look = self.cx.look;
        let updates = self
            .card(Card::Updates)
            .push(form::padded(
                column(self.updates_part()).spacing(form::TIGHT),
            ))
            .push(
                self.switch(
                    Key::CheckUpdates,
                    prefs.check_for_updates,
                    Some(pref(Pref::CheckUpdates(!prefs.check_for_updates))),
                )
                .view(look),
            )
            .push(
                self.switch(
                    Key::Nightlies,
                    prefs.update_nightlies,
                    prefs
                        .check_for_updates
                        .then(|| pref(Pref::Nightlies(!prefs.update_nightlies))),
                )
                .off((!prefs.check_for_updates).then_some("Update checks are turned off."))
                .view(look),
            )
            .push({
                // Kairo's own: installs what the check finds.
                let auto = self.cx.layout.kairo.auto_update;
                self.switch(
                    Key::AutoUpdate,
                    auto,
                    prefs
                        .check_for_updates
                        .then(|| pref(Pref::Kairo(crate::kairo::Switch::AutoUpdate, !auto))),
                )
                .off((!prefs.check_for_updates).then_some("Update checks are turned off."))
                .view(look)
            });
        // Kairo: the log for a bug report, with the version over it, or the
        // folder that holds it, to send the file.
        let troubleshooting = form::section("Troubleshooting")
            .push(form::padded(form::note(
                theme,
                "When something goes wrong, the log says what happened. Copy it into a bug report, or open the folder that holds it.",
            )))
            .push(form::padded(form::buttons([
                action(
                    theme,
                    if settings.log_copied {
                        "Copied"
                    } else {
                        "Copy log"
                    },
                    Kind::Plain,
                    Some(crate::app::settings(Event::CopyLog)),
                )
                .into(),
                action(
                    theme,
                    "Open log folder",
                    Kind::Plain,
                    Some(crate::app::settings(Event::OpenLogFolder)),
                )
                .into(),
            ])));
        // Kairo: only a copy the installer put here can be uninstalled.
        let uninstall = crate::kairo::uninstaller().map(|_| {
            form::section("Uninstall")
                .push(form::padded(form::note(
                    theme,
                    "Removes Kairo from this computer. The uninstaller asks first, and Kairo closes. Your settings and themes stay, in case you install it again.",
                )))
                .push(form::padded(form::buttons([action(
                    theme,
                    "Uninstall Kairo",
                    Kind::Danger,
                    Some(crate::app::settings(Event::Uninstall)),
                )
                .into()])))
        });
        let ink = crate::theme::rgb(theme.text);
        let link = |label, icon, page| -> Element<'a, Message> {
            action(
                theme,
                label,
                Kind::Plain,
                Some(account_message(AccountEvent::Open(page))),
            )
            .icon(look.icon(icon, 18, ink))
            .into()
        };
        let links = form::section("Links").push(form::padded(form::buttons([
            link("Kairo on GitHub", Icon::GitHub, GITHUB),
            link("Releases", Icon::Download, RELEASES),
            link("Yapfast", Icon::Logo, WEBSITE),
            link("Kairo's Discord", Icon::Discord, DISCORD),
        ])));
        let credits = text(
            "Icons from Solar by 480 Design (CC BY 4.0), many of them adapted, and from Lucide (ISC).",
        )
        .size(12)
        .color(theme.faint);
        form::sections(
            std::iter::once(card)
                .chain(updates.view(look))
                .chain(troubleshooting.view(look))
                .chain(uninstall.and_then(|uninstall| uninstall.view(look)))
                .chain(links.view(look))
                .chain(std::iter::once(credits.into())),
        )
    }
}
