//! Kairo's own features and the switches Settings → Kairo turns them on
//! and off with, kept in `layout.json` under `kairo`. Most are on unless
//! turned off; those that change what this account sends are off.

/// Kairo's switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kairo {
    /// Deleted messages stay, in red, and edits keep what they replaced.
    pub message_logger: bool,
    /// The message logger lets bots' deleted messages go.
    pub logger_ignores_bots: bool,
    /// A deleted message of pictures or files alone says "(deleted)".
    pub deleted_tag: bool,
    /// Custom emoji and stickers go as links even when this account could
    /// use them, to try FakeNitro with Nitro.
    pub emoji_links_always: bool,
    /// Device icons beside names in the member list.
    pub platform_indicators: bool,
    /// Online and member counts over a server's member list.
    pub member_count: bool,
    /// Someone's username beside the name a server or friend gave them.
    pub show_usernames: bool,
    /// The time on the message a reply quotes.
    pub reply_timestamps: bool,
    /// Read All under the DM home on the server rail.
    pub read_all_button: bool,
    /// Each profile connection with its service's icon.
    pub connection_icons: bool,
    /// Role colours made readable on the theme's ground: a pale name on a
    /// light theme darker, a dark one on a dark theme lighter, its hue kept.
    pub readable_names: bool,
    /// Kairo's badge: the invisible mark on this account's About Me, so
    /// other Kairo users see a Kairo badge on its profile. Off until chosen.
    pub badge: bool,
    /// Notifications' sound for new messages and mentions.
    pub notification_sound: bool,
    /// A message's quick reactions and buttons as the pointer rests on
    /// it. Off (and in the vertical layout) they come by a right click.
    pub hover_bar: bool,
    /// Installs a release a check finds, then restarts; never in a call.
    pub auto_update: bool,
    /// Fewer closed channels and pictures kept, and the memory Kairo isn't
    /// using given back while it's in the background
    /// (`yapfast_core::discord::set_memory_saver`).
    pub memory_saver: bool,
    /// Spotify, Steam, Zoom, Teams and Epic links open in their apps
    /// when installed (`yapfast_core::links::app_link`).
    pub app_links: bool,
    /// Links to posts on X, Bluesky, TikTok, Reddit and Instagram that this account sends go through a site that previews them (`yapfast_core::links::with_fixed_embeds`).
    pub fix_embeds: bool,
    /// `{time 3pm}` and `{date 2026-12-20}` in what this account sends go as Discord's timestamps (`yapfast_core::kairo_text`).
    pub timestamps: bool,
    /// A notification when a friend is no longer one and this account didn't end it (`yapfast_discord::kairo_friends`).
    pub relationship_alerts: bool,
    /// Shows this account's notes on people next to their names.
    pub notes_by_names: bool,
    /// Right-click menus with shorter rows and gaps.
    pub compact_menus: bool,
    /// One picker button in the message bar, with Spoiler and Preview in the + menu.
    pub compact_bar: bool,
    /// The vertical layout, for a tall window or a portrait monitor.
    pub portrait: Portrait,
    /// The vertical layout is on now (always, or Auto with the window
    /// taller than wide); see [`fit_portrait`].
    #[serde(skip)]
    pub portrait_now: bool,
    /// In the vertical layout, the header's button opened the member list.
    #[serde(skip)]
    pub portrait_members: bool,
}

/// Settings → Kairo → Vertical layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Portrait {
    Off,
    /// Whenever the window is taller than it's wide.
    #[default]
    Auto,
    On,
}

impl Portrait {
    pub const ALL: [Self; 3] = [Self::Off, Self::Auto, Self::On];
    pub const NAMES: [&str; 3] = ["Off", "Auto", "Always"];
}

/// The channel list's width in the vertical layout, at most.
pub const PORTRAIT_SIDEBAR: f32 = 240.0;

/// Fits the vertical layout to the window's `room`. When it turns on or
/// off, the member list closes, and the action returned hides a DM's
/// profile beside it, or shows it again as Settings keep it.
pub fn fit_portrait(
    layout: &mut crate::layout::Layout,
    room: iced::Size,
) -> Option<yapfast_core::application::Action> {
    let kairo = &mut layout.kairo;
    let now = match kairo.portrait {
        Portrait::Off => false,
        Portrait::On => true,
        Portrait::Auto => room.height > room.width,
    };
    if now == kairo.portrait_now {
        return None;
    }
    kairo.portrait_now = now;
    kairo.portrait_members = false;
    Some(yapfast_core::application::Action::ShowProfilePanel(
        !now && !layout.profile_panel_hidden,
    ))
}

impl Default for Kairo {
    fn default() -> Self {
        Self {
            message_logger: true,
            logger_ignores_bots: false,
            deleted_tag: true,
            emoji_links_always: false,
            platform_indicators: true,
            member_count: true,
            show_usernames: true,
            reply_timestamps: true,
            read_all_button: true,
            connection_icons: true,
            readable_names: true,
            badge: false,
            notification_sound: true,
            hover_bar: true,
            auto_update: true,
            memory_saver: true,
            app_links: true,
            fix_embeds: true,
            timestamps: true,
            relationship_alerts: true,
            notes_by_names: true,
            compact_menus: true,
            compact_bar: true,
            portrait: Portrait::Auto,
            portrait_now: false,
            portrait_members: false,
        }
    }
}

/// Kairo's writing tools' words, kept in `layout.json` under `kairo_text`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct KairoText {
    /// Text replacements: `word=text` pairs, comma-separated.
    pub replacements: String,
    /// Keyword alerts: words, comma-separated.
    pub keywords: String,
}

impl KairoText {
    /// Tells the core and the Discord service the words.
    pub fn apply(&self) {
        yapfast_core::kairo_text::set_replacements(&self.replacements);
        yapfast_core::yapfast_discord::kairo_words::set(&self.keywords);
    }
}

/// One of Kairo's switches, as Settings → Kairo flips it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    MessageLogger,
    LoggerIgnoresBots,
    DeletedTag,
    EmojiLinksAlways,
    PlatformIndicators,
    MemberCount,
    ShowUsernames,
    ReplyTimestamps,
    ReadAllButton,
    ConnectionIcons,
    ReadableNames,
    Badge,
    NotificationSound,
    HoverBar,
    AutoUpdate,
    MemorySaver,
    AppLinks,
    FixEmbeds,
    Timestamps,
    RelationshipAlerts,
    NotesByNames,
    CompactMenus,
    CompactBar,
}

impl Kairo {
    /// Tells the core the switches it follows itself: the message logger's
    /// and emoji links'.
    pub fn apply(&self) {
        yapfast_core::yapfast_discord::message_log::set_enabled(self.message_logger);
        yapfast_core::yapfast_discord::message_log::set_ignores_bots(self.logger_ignores_bots);
        yapfast_core::emoji::set_links_always(self.emoji_links_always);
        yapfast_core::discord::set_memory_saver(self.memory_saver);
        yapfast_core::links::set_app_links(self.app_links);
        yapfast_iced_kit::controls::set_compact_menus(self.compact_menus);
        yapfast_core::yapfast_discord::kairo_friends::set(self.relationship_alerts);
        yapfast_core::kairo_text::set_timestamps(self.timestamps);
        yapfast_core::links::set_fix_embeds(self.fix_embeds);
    }

    /// Whether `switch` is on.
    pub fn get(&self, switch: Switch) -> bool {
        match switch {
            Switch::MessageLogger => self.message_logger,
            Switch::LoggerIgnoresBots => self.logger_ignores_bots,
            Switch::DeletedTag => self.deleted_tag,
            Switch::EmojiLinksAlways => self.emoji_links_always,
            Switch::PlatformIndicators => self.platform_indicators,
            Switch::MemberCount => self.member_count,
            Switch::ShowUsernames => self.show_usernames,
            Switch::ReplyTimestamps => self.reply_timestamps,
            Switch::ReadAllButton => self.read_all_button,
            Switch::ConnectionIcons => self.connection_icons,
            Switch::ReadableNames => self.readable_names,
            Switch::Badge => self.badge,
            Switch::NotificationSound => self.notification_sound,
            Switch::HoverBar => self.hover_bar,
            Switch::AutoUpdate => self.auto_update,
            Switch::MemorySaver => self.memory_saver,
            Switch::AppLinks => self.app_links,
            Switch::CompactBar => self.compact_bar,
            Switch::CompactMenus => self.compact_menus,
            Switch::NotesByNames => self.notes_by_names,
            Switch::RelationshipAlerts => self.relationship_alerts,
            Switch::Timestamps => self.timestamps,
            Switch::FixEmbeds => self.fix_embeds,
        }
    }

    /// Flips `switch` to `on`, and tells the core.
    pub fn set(&mut self, switch: Switch, on: bool) {
        let field = match switch {
            Switch::MessageLogger => &mut self.message_logger,
            Switch::LoggerIgnoresBots => &mut self.logger_ignores_bots,
            Switch::DeletedTag => &mut self.deleted_tag,
            Switch::EmojiLinksAlways => &mut self.emoji_links_always,
            Switch::PlatformIndicators => &mut self.platform_indicators,
            Switch::MemberCount => &mut self.member_count,
            Switch::ShowUsernames => &mut self.show_usernames,
            Switch::ReplyTimestamps => &mut self.reply_timestamps,
            Switch::ReadAllButton => &mut self.read_all_button,
            Switch::ConnectionIcons => &mut self.connection_icons,
            Switch::ReadableNames => &mut self.readable_names,
            Switch::Badge => &mut self.badge,
            Switch::NotificationSound => &mut self.notification_sound,
            Switch::HoverBar => &mut self.hover_bar,
            Switch::AutoUpdate => &mut self.auto_update,
            Switch::MemorySaver => &mut self.memory_saver,
            Switch::AppLinks => &mut self.app_links,
            Switch::CompactBar => &mut self.compact_bar,
            Switch::CompactMenus => &mut self.compact_menus,
            Switch::NotesByNames => &mut self.notes_by_names,
            Switch::RelationshipAlerts => &mut self.relationship_alerts,
            Switch::Timestamps => &mut self.timestamps,
            Switch::FixEmbeds => &mut self.fix_embeds,
        };
        *field = on;
        self.apply();
    }
}

/// The uninstaller Kairo's installer leaves beside the program (Inno
/// Setup's `unins000.exe`), for About's Uninstall Kairo. None for a build
/// that wasn't installed with it: a dev build, a copied folder.
pub fn uninstaller() -> Option<std::path::PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let program = std::env::current_exe().ok()?;
    let uninstaller = program.parent()?.join("unins000.exe");
    uninstaller.is_file().then_some(uninstaller)
}

/// Starts the uninstaller, which asks before it removes anything and
/// closes Kairo itself; the caller quits right after so nothing is in use.
/// Settings, the login and themes stay in the data folder, as Discord's
/// own uninstall keeps them.
pub fn start_uninstaller() -> Result<(), String> {
    let uninstaller = uninstaller().ok_or("Kairo wasn't installed with its installer.")?;
    std::process::Command::new(&uninstaller)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| format!("Couldn't start the uninstaller: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_layout_json_keeps_and_defaults_the_rest() {
        let kept: Kairo = serde_json::from_str(r#"{"member_count": false}"#).unwrap();
        assert!(!kept.member_count);
        assert!(kept.message_logger, "on unless turned off");
        assert!(!kept.emoji_links_always, "off unless turned on");
    }
}
