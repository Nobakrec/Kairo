//! Kairo: switches for the features Kairo adds to Yapfast, in cards as the
//! other pages have them. Each is a line in `settings/catalog.rs`, so the
//! search finds it and a card's Reset puts it back.

use iced::{Element, widget::text};

use super::{Pref, pref};
use crate::kairo::{Portrait, Switch};
use crate::settings::{Card, Drop, Key, Page};
use crate::{app::Message, form};

impl<'a> Page<'a> {
    pub(in crate::settings) fn kairo_page(self) -> Element<'a, Message> {
        let look = self.cx.look;
        let theme = look.theme;
        let kairo = &self.cx.layout.kairo;
        let logger = kairo.message_logger;
        let logger_off = (!logger).then_some("The message logger is off.");
        let messages = self
            .card(Card::KairoMessages)
            .push(self.kairo_switch(Key::MessageLogger, Switch::MessageLogger))
            .push(
                self.kairo_row(Key::LoggerIgnoresBots, Switch::LoggerIgnoresBots, logger)
                    .off(logger_off)
                    .view(look),
            )
            .push(
                self.kairo_row(Key::DeletedTag, Switch::DeletedTag, logger)
                    .off(logger_off)
                    .view(look),
            )
            .push(self.kairo_switch(Key::HoverBar, Switch::HoverBar))
            .push(self.kairo_switch(Key::ReplyTimestamps, Switch::ReplyTimestamps))
            .push(self.kairo_switch(Key::EmojiLinksAlways, Switch::EmojiLinksAlways));
        let server_list = self
            .card(Card::KairoServerList)
            .push(self.kairo_switch(Key::ReadAllButton, Switch::ReadAllButton));
        let performance = self
            .card(Card::KairoPerformance)
            .push(self.kairo_switch(Key::MemorySaver, Switch::MemorySaver));
        let links = self
            .card(Card::KairoLinks)
            .push(self.kairo_switch(Key::AppLinks, Switch::AppLinks))
            .push(self.kairo_switch(Key::FixEmbeds, Switch::FixEmbeds));
        let mode = Portrait::ALL
            .iter()
            .position(|mode| *mode == kairo.portrait)
            .unwrap_or(1);
        let layout = self
            .card(Card::KairoLayout)
            .push(self.flip(
                Key::ProfilePanel,
                !self.cx.layout.profile_panel_hidden,
                Pref::ProfilePanel,
            ))
            .push(
                self.row(Key::Portrait)
                    .end(
                        self.end_dropdown(Drop::Portrait, &Portrait::NAMES, mode, |index| {
                            pref(Pref::Portrait(Portrait::ALL[index]))
                        }),
                    )
                    .view(look),
            )
            .push(self.kairo_switch(Key::CompactMenus, Switch::CompactMenus))
            .push(self.kairo_switch(Key::CompactBar, Switch::CompactBar));
        // The badge says under it why it couldn't change, or that it shows.
        let badge_note = match &self.cx.state.kairo_mark {
            Some(Err(why)) => Some(text(why.clone()).size(13).color(theme.danger)),
            Some(Ok(true)) => Some(
                text("Your profile shows the Kairo badge to other Kairo users.")
                    .size(13)
                    .color(theme.muted),
            ),
            _ => None,
        };
        let mut badge = self.kairo_row(Key::Badge, Switch::Badge, true);
        if let Some(note) = badge_note {
            badge = badge.below(note);
        }
        let people = self
            .card(Card::KairoPeople)
            .push(self.kairo_switch(Key::ShowUsernames, Switch::ShowUsernames))
            .push(self.kairo_switch(Key::PlatformIndicators, Switch::PlatformIndicators))
            .push(self.kairo_switch(Key::ReadableNames, Switch::ReadableNames))
            .push(self.kairo_switch(Key::ConnectionIcons, Switch::ConnectionIcons))
            .push(badge.view(look))
            .push(self.kairo_switch(Key::MemberCount, Switch::MemberCount))
            .push(self.kairo_switch(Key::NotesByNames, Switch::NotesByNames))
            .push(self.kairo_switch(Key::RelationshipAlerts, Switch::RelationshipAlerts));
        let words = &self.cx.layout.kairo_text;
        let writing = self
            .card(Card::KairoWriting)
            .push(
                self.row(Key::Replacements)
                    .below(
                        form::field(
                            theme,
                            "kairo-replacements",
                            "shrug=¯\\_(ツ)_/¯, brb=be right back",
                            &words.replacements,
                        )
                        .on_input(|typed| pref(Pref::KairoText(true, typed))),
                    )
                    .view(look),
            )
            .push(self.kairo_switch(Key::Timestamps, Switch::Timestamps))
            .push(
                self.row(Key::Keywords)
                    .below(
                        form::field(theme, "kairo-keywords", "kairo, my name", &words.keywords)
                            .on_input(|typed| pref(Pref::KairoText(false, typed))),
                    )
                    .view(look),
            );
        form::sections(
            [
                messages,
                server_list,
                performance,
                links,
                layout,
                people,
                writing,
            ]
            .into_iter()
            .filter_map(|card| card.view(look)),
        )
    }

    /// One of Kairo's switches as its row, which flips it while `enabled`.
    fn kairo_row(self, key: Key, which: Switch, enabled: bool) -> form::Row<'a, Message> {
        let on = self.cx.layout.kairo.get(which);
        self.switch(key, on, enabled.then(|| pref(Pref::Kairo(which, !on))))
    }

    /// One of Kairo's switches, always changeable.
    fn kairo_switch(self, key: Key, which: Switch) -> Element<'a, Message> {
        self.kairo_row(key, which, true).view(self.cx.look)
    }
}
