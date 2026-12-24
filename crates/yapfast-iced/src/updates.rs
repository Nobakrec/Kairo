//! Updates: the desktop's `Updates` looks at the releases and installs one
//! (`desktop.rs`); this asks for a look when the check is turned on, on
//! Check now, once at start with the check on and every six hours after,
//! shows what it found, and tells of a newer release once in a
//! notification that opens About. Nothing installs unless Update and
//! restart is pressed; once the update is ready, the window ends so `main`
//! can finish it. It runs with Settings closed; About only shows it
//! (`settings/updates.rs`).

use std::{sync::Mutex, time::Duration};

use iced::Task;

use crate::{
    app::{App, Message},
    desktop::{self, ABOUT, UpdateChoices, UpdateStatus, UpdatesShown},
    layout::Layout,
    settings::Section,
};
use yapfast_core::i18n::{self, tr};

/// How long between looks while Yapfast runs. GitHub allows an address 60
/// requests an hour without an account.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Debug)]
pub enum Event {
    /// Six hours went by.
    Due,
    /// Kairo: a minute went by with an update waiting to install itself.
    AutoInstall,
    CheckNow,
    Install,
    Cancel,
    Skip,
    /// The offered release's page, in the browser.
    View,
    /// The banner's Later: hides it for this release until Kairo starts again.
    Later,
}

/// The release the update banner was put off for with Later, this run only:
/// the next start offers it again, and a newer release shows at once.
static LATER: Mutex<Option<String>> = Mutex::new(None);

/// What the banner across the top of the window says about updates.
pub struct Banner {
    /// The release offered, `v0.4.2`.
    pub tag: String,
    pub shown: UpdatesShown,
}

/// The update banner's contents: a newer release this copy can take, or one
/// downloading or that failed to install. Nothing for a copy that can't look
/// (a build from source), when it's current, skipped, or put off with Later.
pub fn banner(layout: &Layout) -> Option<Banner> {
    let updates = desktop::desktop().updates()?;
    let choices = choices(layout);
    let shown = updates.shown(&choices);
    let offered = updates.offered(&choices)?;
    if shown.installing {
        return Some(Banner {
            tag: offered.tag,
            shown,
        });
    }
    let failed = !shown.install_error.is_empty();
    if offered.skipped || !(failed || shown.status == UpdateStatus::Available) {
        return None;
    }
    let later = LATER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if later.as_deref() == Some(offered.tag.as_str()) {
        return None;
    }
    Some(Banner {
        tag: offered.tag,
        shown,
    })
}

/// What the person chose of updates: nightlies or not, and the release
/// skipped.
pub fn choices(layout: &Layout) -> UpdateChoices {
    let prefs = &layout.prefs;
    UpdateChoices {
        nightlies: prefs.update_nightlies,
        skipped: prefs.skipped_update.clone(),
    }
}

/// What About shows of the updates, where the desktop offers them.
pub fn shown(layout: &Layout) -> Option<UpdatesShown> {
    Some(desktop::desktop().updates()?.shown(&choices(layout)))
}

pub fn update_choices(app: &App) -> UpdateChoices {
    choices(&app.layout)
}

/// Looks at the releases; `announce` tells of a newer one in a
/// notification, as a look nobody asked for does.
pub fn look_for_updates(app: &mut App, announce: bool) {
    let Some(updates) = desktop::desktop().updates() else {
        return;
    };
    app.announce_updates |= announce;
    updates.look();
}

/// The look or the update went further: a release to tell of, or an
/// update ready to finish.
pub fn updates_heard(app: &mut App) -> Task<Message> {
    let Some(updates) = desktop::desktop().updates() else {
        return Task::none();
    };
    if updates.ready() {
        tracing::info!("the update is ready; ending to finish it");
        crate::exit_for(crate::Exit::Update);
        return app.quit();
    }
    let choices = update_choices(app);
    let shown = updates.shown(&choices);
    if app.announce_updates && shown.status != UpdateStatus::Checking {
        app.announce_updates = false;
        // Kairo: install it now instead of telling of it, unless a call
        // is on (the next check, six hours on, tries again).
        match auto_install(app, updates, &choices) {
            Auto::Installing => return Task::none(),
            // It installs once Kairo is left alone; nothing to tell yet.
            Auto::Waiting => {
                app.auto_update_waiting = true;
                return Task::none();
            }
            Auto::No => {}
        }
        announce_update(app, updates.offered(&choices));
    }
    Task::none()
}

/// How long after starting an update may install itself with the window
/// open.
const STARTING: Duration = Duration::from_secs(90);

/// The update installing itself began in the tray, so Kairo starts there
/// again (`main` adds `--background`).
static RESTART_IN_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the update `main` is finishing should start Kairo in the tray.
pub fn restart_in_tray() -> bool {
    RESTART_IN_TRAY.load(std::sync::atomic::Ordering::Relaxed)
}

/// What Install updates automatically does with what the check found.
enum Auto {
    Installing,
    /// Later: a restart now would lose something, or interrupt someone.
    Waiting,
    No,
}

/// Kairo's Install updates automatically: installs a release the check
/// found, and restarts, once a restart loses nothing and interrupts no
/// one: not in a call, not with a message written and not sent (drafts
/// aren't kept across a restart), and either just after starting or while
/// the window is closed to the tray. A release
/// it installed once and still sees offered didn't take (the installer
/// failed or was stopped), so it isn't tried again by itself, which would
/// restart Kairo over and over; it's told of instead.
fn auto_install(
    app: &mut App,
    updates: &dyn desktop::Updates,
    choices: &desktop::UpdateChoices,
) -> Auto {
    let shown = updates.shown(choices);
    if !app.layout.kairo.auto_update
        || !app.layout.prefs.check_for_updates
        || shown.status != UpdateStatus::Available
        || !shown.can_install
        || shown.installing
    {
        return Auto::No;
    }
    if app.layout.prefs.auto_installed_update.as_deref() == Some(&shown.latest) {
        tracing::warn!(release = %shown.latest, "an update installed by itself didn't take; telling of it instead");
        return Auto::No;
    }
    let state = app.client.state();
    // Just started, before anything's written, a restart costs nothing, as
    // Discord's updater restarts as it starts. Later, only from the tray,
    // and back into it: never over a game or a page someone's reading.
    let starting = app.started.elapsed() < STARTING;
    let in_tray = app.shell.window.is_none();
    if state.voice.active() || state.unsent() || !(starting || in_tray) {
        return Auto::Waiting;
    }
    RESTART_IN_TRAY.store(in_tray, std::sync::atomic::Ordering::Relaxed);
    tracing::info!(release = %shown.latest, in_tray, "installing the update by itself");
    app.layout.prefs.auto_installed_update = Some(shown.latest.clone());
    crate::layout::store(app.client.root(), "auto_installed_update", &shown.latest);
    updates.install(choices);
    Auto::Installing
}

/// Tells of the newest release in a notification, once for each release,
/// unless notifications are off or the person skipped it.
fn announce_update(app: &mut App, offered: Option<desktop::Offered>) {
    let Some(offered) = offered.filter(|offered| !offered.skipped) else {
        return;
    };
    let prefs = &mut app.layout.prefs;
    if prefs.announced_update.as_deref() == Some(offered.tag.as_str()) {
        return;
    }
    prefs.announced_update = Some(offered.tag.clone());
    crate::layout::store(app.client.root(), "announced_update", &offered.tag);
    if !app.layout.prefs.notifications.unwrap_or(true) {
        return;
    }
    if let Some(notifier) = &app.shell.notifier {
        notifier.show(
            yapfast_core::chat::Alert {
                room: ABOUT.into(),
                title: i18n::fill(tr("Kairo {} is available"), &[&offered.tag]),
                body: tr("Click to see what's new.").into(),
                picture: None,
                call: false,
                mention: false,
                quiet: false,
                volume: None,
                plugin: None,
            },
            true,
        );
    }
}

pub fn update(app: &mut App, event: Event) -> Task<Message> {
    let Some(updates) = desktop::desktop().updates() else {
        return Task::none();
    };
    let choices = update_choices(app);
    match event {
        Event::Due => {
            if app.layout.prefs.check_for_updates {
                look_for_updates(app, true);
            }
        }
        Event::AutoInstall => {
            if app.auto_update_waiting {
                match auto_install(app, updates, &choices) {
                    Auto::Waiting => {}
                    // Installing, or no longer to install (turned off, or
                    // already current): either way the wait ends.
                    Auto::Installing | Auto::No => app.auto_update_waiting = false,
                }
            }
        }
        Event::CheckNow => look_for_updates(app, false),
        Event::Install => updates.install(&choices),
        Event::Cancel => updates.cancel(),
        Event::Skip => {
            if let Some(offered) = updates.offered(&choices).filter(|offered| !offered.skipped) {
                crate::layout::store(app.client.root(), "skipped_update", &offered.tag);
                app.layout.prefs.skipped_update = Some(offered.tag);
            }
        }
        Event::View => {
            if let Some(offered) = updates.offered(&choices) {
                crate::browser::open(&offered.page);
            }
        }
        Event::Later => {
            if let Some(offered) = updates.offered(&choices) {
                *LATER
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(offered.tag);
            }
        }
    }
    Task::none()
}

/// An update downloads: About and the update banner show how far, a few
/// times a second. Only while one downloads, so it costs nothing otherwise.
pub fn updates_installing(_app: &App) -> bool {
    desktop::desktop()
        .updates()
        .is_some_and(|updates| updates.installing())
}

/// Settings on About, as the release's notification opens it.
pub fn open_about(app: &mut App) -> Task<Message> {
    app.open_settings(Section::About)
}
