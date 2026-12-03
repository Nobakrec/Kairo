//! Kairo: switches for the features Kairo adds to Yapfast.

use iced::{Element, widget::text};

use super::{Pref, pref};
use crate::kairo::{Portrait, Switch};
use crate::settings::Page;
use crate::{app::Message, form};

impl<'a> Page<'a> {
    pub(in crate::settings) fn kairo_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let kairo = &self.cx.layout.kairo;
        let heading = |words: &'a str| -> Element<'a, Message> {
            text(words)
                .size(12)
                .font(crate::fonts::SEMIBOLD)
                .color(theme.muted)
                .into()
        };
        iced::widget::column(vec![
            form::title(theme, "Kairo"),
            heading("MESSAGES"),
            self.flip(
                "Message Logger",
                "Deleted messages stay in the chat in red, and edited ones show what they said before. Only what you saw while Kairo was open. Right-click a deleted one to remove it.",
                kairo.message_logger,
                |on| Pref::Kairo(Switch::MessageLogger, on),
            ),
            self.flip(
                "Ignore bots",
                "The message logger lets bots' deleted messages go.",
                kairo.logger_ignores_bots,
                |on| Pref::Kairo(Switch::LoggerIgnoresBots, on),
            ),
            self.flip(
                "Tag deleted pictures and files",
                "A deleted message with only pictures or files says (deleted), since it has no text to turn red.",
                kairo.deleted_tag,
                |on| Pref::Kairo(Switch::DeletedTag, on),
            ),
            self.flip(
                "Buttons on hover",
                "Quick reactions, reply and more show over a message as you point at it. Off, right-click a message for them instead. The vertical layout always leaves them to the right click.",
                kairo.hover_bar,
                |on| Pref::Kairo(Switch::HoverBar, on),
            ),
            self.flip(
                "Show reply times",
                "The message a reply quotes shows when it was sent.",
                kairo.reply_timestamps,
                |on| Pref::Kairo(Switch::ReplyTimestamps, on),
            ),
            self.flip(
                "Always send emoji as links",
                "Custom emoji and stickers go as picture links even when you could use them. Without Nitro, the ones you can't use always go as links. Turn this on to try it while you have Nitro.",
                kairo.emoji_links_always,
                |on| Pref::Kairo(Switch::EmojiLinksAlways, on),
            ),
            heading("SERVER LIST"),
            self.flip(
                "Read All button",
                "A Read All button under the Direct Messages button marks every server and DM read at once.",
                kairo.read_all_button,
                |on| Pref::Kairo(Switch::ReadAllButton, on),
            ),
            heading("PERFORMANCE"),
            self.flip(
                "Memory saver",
                "Keeps 15 closed channels ready instead of 40, and fewer pictures off screen, and gives back the memory Kairo isn't using once it's been in the background for half a minute. A channel past them opens from this device's copy and catches up, as after a restart.",
                kairo.memory_saver,
                |on| Pref::Kairo(Switch::MemorySaver, on),
            ),
            heading("LINKS"),
            self.flip(
                "Open links in their apps",
                "Spotify songs, Steam pages, Zoom and Teams meetings and Epic Games store pages open in their apps when they're installed, instead of the browser. On Windows.",
                kairo.app_links,
                |on| Pref::Kairo(Switch::AppLinks, on),
            ),
            heading("LAYOUT"),
            self.flip(
                "Show profiles in DMs",
                "The profile of who you're talking to shows beside a DM. Off keeps it closed; the header's profile button still opens it for a moment.",
                !self.cx.layout.profile_panel_hidden,
                Pref::ProfilePanel,
            ),
            {
                let mode = Portrait::ALL
                    .iter()
                    .position(|mode| *mode == kairo.portrait)
                    .unwrap_or(1);
                iced::widget::column![
                    text("Vertical layout").size(16).color(theme.text),
                    text("For a tall window or a portrait monitor. The channel list narrows, and the member list and a DM's profile stay closed until you open them from the header, so messages get the room. Auto turns it on whenever the window is taller than it's wide.")
                        .size(14)
                        .color(theme.muted),
                    crate::controls::choices_within(theme, &Portrait::NAMES, mode, 360.0, |index| {
                        pref(Pref::Portrait(Portrait::ALL[index]))
                    }),
                ]
                .spacing(8)
                .into()
            },
            heading("PEOPLE"),
            self.flip(
                "Show usernames",
                "Someone's username shows beside the nickname a server or you gave them, so you always know who's who.",
                kairo.show_usernames,
                |on| Pref::Kairo(Switch::ShowUsernames, on),
            ),
            self.flip(
                "Platform indicators",
                "Icons beside names in the member list show which devices people are on: desktop, web or phone.",
                kairo.platform_indicators,
                |on| Pref::Kairo(Switch::PlatformIndicators, on),
            ),
            self.flip(
                "Readable name colours",
                "Role colours too pale for a light theme, or too dark for a dark one, are shaded until they read, keeping their colour.",
                kairo.readable_names,
                |on| Pref::Kairo(Switch::ReadableNames, on),
            ),
            self.flip(
                "Connection icons",
                "Each account in a profile's Connections shows its service's icon, from Google's favicon service, which is only asked for the service's site.",
                kairo.connection_icons,
                |on| Pref::Kairo(Switch::ConnectionIcons, on),
            ),
            self.flip(
                "Kairo badge",
                "Other Kairo users see a Kairo badge on your profile. It works by adding a few invisible characters to the end of your About Me; turning this off takes them away. Discord and its apps show nothing different.",
                kairo.badge,
                |on| Pref::Kairo(Switch::Badge, on),
            ),
            match &self.cx.state.kairo_mark {
                Some(Err(why)) => text(why.clone()).size(13).color(theme.danger).into(),
                Some(Ok(true)) => text("Your profile shows the Kairo badge to other Kairo users.")
                    .size(13)
                    .color(theme.muted)
                    .into(),
                _ => iced::widget::Space::new().height(0).into(),
            },
            self.flip(
                "Member count",
                "How many members are online, and how many a server has, over its member list.",
                kairo.member_count,
                |on| Pref::Kairo(Switch::MemberCount, on),
            ),
            heading("VOICE"),
            self.flip(
                "Volume booster",
                "People's voice and stream volume sliders go to 400% instead of 200%.",
                kairo.volume_boost,
                |on| Pref::Kairo(Switch::VolumeBoost, on),
            ),
        ])
        .spacing(16)
        .into()
    }
}
