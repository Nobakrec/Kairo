//! Notifications: desktop notifications, what they show, and on Windows
//! the taskbar's flash; then Kairo's sound for them, on or off, the sound
//! set, and each one's own file (the Sounds page's rows).

use iced::{
    Element,
    widget::{column, text},
};
use yapfast_core::{
    sounds::{Sound, SoundSet},
    themes::media::SoundSlot,
};

use super::sounds::{self, SOUND_SETS};
use super::{Pref, pref};
use crate::settings::{Card, Drop, Key, Page};
use crate::{
    app::Message,
    controls::{Kind, action},
    form,
    kairo::Switch,
};
use yapfast_core::i18n::{self, tr};

impl<'a> Page<'a> {
    pub(in crate::settings) fn notifications_page(self) -> Element<'a, Message> {
        let look = self.cx.look;
        let prefs = &self.cx.layout.prefs;
        let on = prefs.notifications.unwrap_or(true);
        let rules = if cfg!(feature = "matrix") && self.linked() {
            tr(
                "Each Discord server's notification settings and your Matrix notification rules decide",
            )
        } else if cfg!(feature = "matrix") {
            tr("Your Matrix notification rules decide")
        } else {
            tr("Each Discord server's notification settings decide")
        };
        let words = prefs.notification_text.unwrap_or(true);
        let more = crate::app::settings(crate::settings::Event::More(Key::Notifications));
        let mut card = self
            .card(Card::Notifications)
            .push(
                self.row(Key::Notifications)
                    .more(
                        i18n::fill(
                            tr("{} which messages notify: usually DMs and mentions."),
                            &[&rules],
                        ),
                        self.s.more == Some(Key::Notifications),
                        more,
                    )
                    .switch(look.theme, on, Some(pref(Pref::Notifications(!on))))
                    .view(look),
            )
            .push(
                self.switch(
                    Key::NotificationText,
                    words,
                    on.then(|| pref(Pref::NotificationText(!words))),
                )
                .off((!on).then_some(tr("Desktop notifications are off.")))
                .view(look),
            );
        // Only on Windows, as Discord's client offers it: on Linux an
        // attention request can bring the window forward or switch the
        // desktop to it, which a message mustn't.
        if cfg!(windows) {
            card = card.push(self.flip(
                Key::FlashTaskbar,
                prefs.flash_taskbar.unwrap_or(true),
                Pref::FlashTaskbar,
            ));
        }
        form::sections(
            card.view(look)
                .into_iter()
                .chain(self.notification_sounds()),
        )
    }

    /// Kairo's sound for notifications: on or off, the set it's from, and
    /// the message's and mention's own files.
    fn notification_sounds(self) -> Option<Element<'a, Message>> {
        let look = self.cx.look;
        let theme = look.theme;
        let voice = &self.cx.layout.voice;
        let sound_on = self.cx.layout.kairo.notification_sound;
        let mut card = self.card(Card::NotificationSound).push(self.flip(
            Key::NotificationSound,
            sound_on,
            |on| Pref::Kairo(Switch::NotificationSound, on),
        ));
        if sound_on {
            let set = SoundSet::ALL
                .iter()
                .position(|set| *set == voice.sound_set)
                .unwrap_or(0);
            card = card.push(
                self.row(Key::SoundSet)
                    .end(
                        self.end_dropdown(Drop::SoundSet, &SOUND_SETS, set, |index| {
                            pref(Pref::SoundSet(index))
                        }),
                    )
                    .view(look),
            );
            for (sound, name) in [(Sound::Message, "A message"), (Sound::Mention, "A mention")] {
                card = card.push(form::padded(self.sound_row(
                    SoundSlot::of_sound(sound),
                    text(name).size(15).color(theme.text).into(),
                )));
            }
            card = card.push(form::padded(if voice.uses_custom_sounds() {
                form::note(
                    theme,
                    "Choose Custom in a sound's menu to use your own file: WAV, Ogg, Opus or MP3, up to 1 MiB and 4 seconds.",
                )
            } else {
                column![
                    form::note(
                        theme,
                        "The sound set changes every sound. To use your own files, turn on your own sounds.",
                    ),
                    action(
                        theme,
                        "Use my own sound files",
                        Kind::Plain,
                        Some(sounds::message(sounds::Event::Enable(true))),
                    )
                    .small(),
                ]
                .spacing(form::TIGHT)
                .into()
            }));
        }
        card.view(look)
    }
}
