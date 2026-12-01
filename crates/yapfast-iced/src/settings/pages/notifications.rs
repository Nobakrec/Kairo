//! Notifications: desktop notifications, what they show, and on Windows
//! the taskbar's flash; then Kairo's sound for them, on or off, the sound
//! set, and each one's own file (the Sounds page's rows).

use iced::{Element, widget::text};
use yapfast_core::{sounds::Sound, themes::media::SoundSlot};

use super::sounds::{self, SOUND_SETS};
use super::{Pref, pref};
use crate::settings::Page;
use crate::{
    app::Message,
    controls::{Kind, action},
    form::{self, switch},
    kairo::Switch,
};

impl<'a> Page<'a> {
    pub(in crate::settings) fn notifications_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let prefs = &self.cx.layout.prefs;
        let on = prefs.notifications.unwrap_or(true);
        let rules = if cfg!(feature = "matrix") && self.linked() {
            "Each Discord server's notification settings and your Matrix notification rules decide"
        } else if cfg!(feature = "matrix") {
            "Your Matrix notification rules decide"
        } else {
            "Each Discord server's notification settings decide"
        };
        let words = prefs.notification_text.unwrap_or(true);
        let mut parts = vec![
            form::title(theme, "Notifications"),
            switch(
                "Show desktop notifications",
                on,
                Some(pref(Pref::Notifications(!on))),
            )
            .description(format!(
                "For new messages while Kairo isn't in front. {rules} which: usually DMs and mentions. Clicking one opens the conversation."
            ))
            .view(self.cx.look),
            switch(
                "Show what messages say",
                words,
                on.then(|| pref(Pref::NotificationText(!words))),
            )
            .description("Off shows only who wrote and where, for a screen others can see.")
            .view(self.cx.look),
        ];
        // Only on Windows, as Discord's client offers it: on Linux an
        // attention request can bring the window forward or switch the
        // desktop to it, which a message mustn't.
        if cfg!(windows) {
            parts.push(self.flip(
                "Flash the taskbar",
                "With a notification, until you come back to Kairo. The window's title counts mentions and DMs waiting either way.",
                prefs.flash_taskbar.unwrap_or(true),
                Pref::FlashTaskbar,
            ));
        }
        parts.push(self.notification_sounds());
        form::page(parts)
    }

    /// Kairo's sound for notifications: on or off, the set it's from, and
    /// the message's and mention's own files.
    fn notification_sounds(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let voice = &self.cx.layout.voice;
        let sound_on = self.cx.layout.kairo.notification_sound;
        let mut group = vec![
            form::heading(theme, "SOUND"),
            switch(
                "Notification sound",
                sound_on,
                Some(pref(Pref::Kairo(Switch::NotificationSound, !sound_on))),
            )
            .description("A sound for new messages and mentions, as notifications come. Off is silent; call and voice sounds are on the Sounds page.")
            .view(self.cx.look),
        ];
        if sound_on {
            let set = yapfast_core::sounds::SoundSet::ALL
                .iter()
                .position(|set| *set == voice.sound_set)
                .unwrap_or(0);
            group.push(text("Sound").size(14).color(theme.text).into());
            group.push(crate::controls::choices_within(
                theme,
                &SOUND_SETS,
                set,
                520.0,
                |index| pref(Pref::SoundSet(index)),
            ));
            for (sound, name) in [(Sound::Message, "A message"), (Sound::Mention, "A mention")] {
                group.push(self.sound_row(
                    SoundSlot::of_sound(sound),
                    text(name).size(14).color(theme.text).into(),
                ));
            }
            if voice.uses_custom_sounds() {
                group.push(form::note(
                    theme,
                    "Choose Custom in a sound's menu to use your own file: WAV, Ogg, Opus or MP3, up to 1 MiB and 4 seconds.",
                ));
            } else {
                group.push(form::note(
                    theme,
                    "The sound set changes every sound. To use a file of your own for these, turn on your own sounds.",
                ));
                group.push(
                    action(
                        theme,
                        "Use my own sound files",
                        Kind::Plain,
                        Some(sounds::message(sounds::Event::Enable(true))),
                    )
                    .small()
                    .into(),
                );
            }
        }
        form::group(group)
    }
}
