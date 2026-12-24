//! Every setting Settings' pages show, in one table: its name, the card
//! and page it's on, one line saying what it does, the longer explanation
//! behind its info button, and words a search finds it by.
//!
//! The pages draw a setting's row from here (`Page::row`), the search
//! lists the rows that match ([`found`]), and a card's Reset puts back
//! those of its settings that have a default ([`restore`]). A new setting
//! gets a line in [`catalog!`], under its card, and its row on its page.
//!
//! What a page has that isn't a setting (an editor, a list, a button) is
//! a [`Place`] in [`PLACES`]: the search finds it and opens its page.

use yapfast_core::{
    application::AppState,
    i18n::{later, tr},
    noise::{DEFAULT_SENSITIVITY, Strength, Suppressor},
    push_to_talk::DEFAULT_RELEASE_DELAY,
    themes::Performance,
    voice_modules::{DEFAULT_KBPS, LEAST_KBPS},
};

use super::{
    Event, Section,
    appearance::{Cosmetic, Event as Look},
    desktop_icons::Event as DesktopIcon,
    pages::Pref,
    theme_marketplace::Tab,
    voice::Event as Voice,
};
use crate::kairo::{Kairo, Portrait, Switch};
use crate::layout::{Animate, AnimationKind, DEFAULT_TEXT_SIZE, InputMode, Layout, SCROLL_SPEEDS};

/// A card of a settings page: a titled group of settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Devices,
    Input,
    Processing,
    Video,
    VoiceAdvanced,
    Sounds,
    Soundboard,
    MessageDisplay,
    MessageSending,
    MessageShortcuts,
    Notifications,
    Language,
    DateTime,
    Reading,
    Density,
    Motion,
    Animations,
    Theme,
    Font,
    Text,
    Menus,
    Sidebar,
    People,
    ThemeApplied,
    ThemeMotion,
    AppIcon,
    TitleBar,
    SeeThrough,
    Startup,
    Performance,
    Network,
    Developer,
    DiscordSync,
    Games,
    Updates,
    /// Kairo's sound for notifications, on Notifications.
    NotificationSound,
    /// Kairo's own page.
    KairoMessages,
    KairoServerList,
    KairoPerformance,
    KairoLinks,
    KairoLayout,
    KairoPeople,
    KairoVoice,
    KairoWriting,
}

impl Card {
    /// The card's title on its page.
    pub fn title(self) -> &'static str {
        match self {
            Card::Devices => "Devices",
            Card::Input => "Input",
            Card::Processing => "Voice processing",
            Card::Video => "Video and streams",
            Card::VoiceAdvanced => "Advanced",
            Card::Network => "Network",
            Card::Sounds => "Sounds",
            Card::Soundboard => "Soundboard",
            Card::MessageDisplay => "Display",
            Card::MessageSending => "Sending",
            Card::MessageShortcuts => "Shortcuts",
            Card::Notifications => "Desktop notifications",
            Card::Language => "App language",
            Card::DateTime => "Date and time",
            Card::Reading => "Reading",
            Card::Density => "Visual density",
            Card::Motion => "Motion",
            Card::Animations => "Moving pictures",
            Card::Theme => "Theme",
            Card::Font => "Font",
            Card::Text => "Text",
            Card::Menus => "Menus",
            Card::Sidebar => "Sidebar and member list",
            Card::People => "Other people's profiles",
            Card::ThemeApplied => "Applied theme",
            Card::ThemeMotion => "Performance and motion",
            Card::AppIcon => "Icons",
            Card::TitleBar => "Title bar",
            Card::SeeThrough => "Transparency",
            Card::Startup => "Starting and closing",
            Card::Performance => "Performance",
            Card::Developer => "Developer",
            Card::DiscordSync => "Privacy and sync",
            Card::Games => "Sharing",
            Card::Updates => "Updates",
            Card::NotificationSound => "Sound",
            Card::KairoMessages => "Messages",
            Card::KairoServerList => "Server list",
            Card::KairoPerformance => "Performance",
            Card::KairoLinks => "Links",
            Card::KairoLayout => "Layout",
            Card::KairoPeople => "People",
            Card::KairoVoice => "Voice",
            Card::KairoWriting => "Writing",
        }
    }

    /// The page it's on.
    pub fn section(self) -> Section {
        match self {
            Card::Devices | Card::Input | Card::Processing | Card::Video | Card::VoiceAdvanced => {
                Section::Voice
            }
            Card::Sounds | Card::Soundboard => Section::Sounds,
            Card::MessageDisplay | Card::MessageSending | Card::MessageShortcuts => {
                Section::Messages
            }
            Card::Notifications | Card::NotificationSound => Section::Notifications,
            Card::Language | Card::DateTime => Section::LanguageTime,
            Card::Reading | Card::Density | Card::Motion | Card::Animations => {
                Section::Accessibility
            }
            Card::Theme | Card::Font | Card::Text | Card::Menus | Card::Sidebar | Card::People => {
                Section::Appearance
            }
            Card::ThemeApplied | Card::ThemeMotion => Section::Themes,
            Card::AppIcon | Card::TitleBar | Card::SeeThrough | Card::Startup => Section::Window,
            Card::Performance | Card::Network | Card::Developer => Section::Advanced,
            Card::DiscordSync => Section::Discord,
            Card::Games => Section::Games,
            Card::Updates => Section::About,
            Card::KairoMessages
            | Card::KairoServerList
            | Card::KairoPerformance
            | Card::KairoLinks
            | Card::KairoLayout
            | Card::KairoPeople
            | Card::KairoVoice
            | Card::KairoWriting => Section::Kairo,
        }
    }

    /// Folded until opened: the settings few people change.
    pub fn folds(self) -> bool {
        matches!(self, Card::VoiceAdvanced | Card::Network)
    }
}

/// A setting as the table has it.
pub struct Entry {
    pub key: Key,
    pub card: Card,
    pub label: &'static str,
    /// One line saying what it does.
    pub hint: &'static str,
    /// The rest, behind the row's info button.
    pub more: &'static str,
    /// Words a search finds it by, besides its own.
    pub words: &'static str,
}

/// The settings (`Key`) and their table (`CATALOG`), in one order.
macro_rules! catalog {
    ($($key:ident in $card:ident: $label:expr, $hint:expr, $more:expr, $words:expr;)*) => {
        /// A setting: one row of a settings page.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key {
            $($key),*
        }

        /// Every setting, in its page's order; `Key as usize` is its place.
        pub const CATALOG: &[Entry] = &[
            $(Entry {
                key: Key::$key,
                card: Card::$card,
                label: $label,
                hint: $hint,
                more: $more,
                words: $words,
            }),*
        ];
    };
}

catalog! {
    // Voice & Video.
    Microphone in Devices: "Microphone", "", "", "input device mic";
    MicrophoneVolume in Devices: "Microphone volume", "How loud you are in calls", "", "input gain";
    Speakers in Devices: "Speakers", "", "", "output device headphones";
    SpeakerVolume in Devices: "Speaker volume", "How loud calls are for you", "", "output";
    MicTest in Devices: "Mic test",
        "Hear yourself how others hear you",
        "Wear headphones or it'll echo.",
        "microphone check playback";
    InputMode in Input: "Input mode",
        "Voice activity sends when you talk. Push to talk sends while you hold a key",
        "", "ptt";
    InputSensitivity in Input: "Input sensitivity",
        "Your mic only sends when you're louder than the handle",
        "The bar shows your mic after noise suppression. Sounds that aren't your voice need to be a lot louder to get through.",
        "voice activity gate threshold level";
    PushToTalkKeybind in Input: "Push to talk keybind", "What you hold to talk", "", "ptt shortcut";
    PushToTalkDelay in Input: "Push to talk release delay",
        "How long your mic stays on after you let go",
        "Raise it if the ends of your words get cut off.",
        "ptt";
    UnmuteOnJoin in Input: "Turn on your microphone when you join a call",
        "Turn it off to join calls muted", "", "mute";
    NoiseSuppression in Processing: "Noise suppression",
        "Gets rid of background noise",
        "DeepFilterNet also removes typing and sudden noises. RNNoise is lighter on your PC. Off sends your mic as is.",
        "deepfilternet rnnoise krisp background";
    NoiseStrength in Processing: "Noise suppression strength",
        "How much noise gets removed",
        "Full removes the most but can cut off quiet laughs. Light sounds more natural but lets some noise in.",
        "full medium light";
    LevelVoice in Processing: "Even out your voice",
        "Keeps your volume steady if you move around",
        "",
        "automatic gain control agc leveling";
    RoomEcho in Processing: "Take out your room's echo",
        "For empty rooms that make you sound far away",
        "Uses a bit more CPU and adds 10 ms of delay.",
        "dereverb reverb";
    Camera in Video: "Camera", "", "", "webcam video device";
    CameraTest in Video: "Camera preview", "See yourself before you join", "", "webcam test video";
    GpuEncoding in Video: "Encode streams with the GPU",
        "Your graphics card handles your streams, so your CPU doesn't have to",
        "Looks better at low bitrates too. If it's off or your GPU can't do it, Kairo uses your CPU.",
        "hardware acceleration nvenc vaapi amf go live screen share";
    LivePreview in Video: "Enhanced live preview quality",
        "See your own stream at full quality",
        "Uses more of your PC. Starts with your next stream.",
        "go live screen share";
    HideShareCursor in Video: "Hide cursor when sharing",
        "Your mouse won't show when you share your screen. Starts with your next stream",
        "", "go live screen share screenshare";
    RawMicrophone in VoiceAdvanced: "Raw microphone",
        "Sends your mic with nothing done to it",
        if cfg!(windows) {
            "For Equalizer APO and stuff like that. Turns off echo cancellation, noise suppression and voice activity's cutoff, so your mic is always sending unless you use push to talk. Windows' own mic effects turn on."
        } else {
            "For EasyEffects and stuff like that. Turns off echo cancellation, noise suppression and voice activity's cutoff, so your mic is always sending unless you use push to talk."
        },
        "unprocessed easyeffects equalizer apo";
    StereoMicrophone in VoiceAdvanced: "Stereo microphone",
        "Sends left and right separately",
        "This turns off Kairo's voice processing. Phones and the browser might still play it as mono.",
        "channels audio interface";
    Bitrate in VoiceAdvanced: "Bitrate",
        "Higher sounds better but uses more data. Kairo uses 128 kbps by default",
        "Discord uses 64 kbps in most channels. The max is 384 kbps.",
        "kbps quality opus";
    ConstantBitrate in VoiceAdvanced: "Constant bitrate",
        "Uses the full bitrate all the time, even when it's quiet",
        "", "cbr";
    MicrophoneBoost in VoiceAdvanced: "Microphone boost",
        "Makes a quiet mic louder",
        "Too much will make loud sounds clip.",
        "gain db quiet";
    PacketPriority in VoiceAdvanced: "Quality of Service high packet priority",
        "Tells your router to put your calls first",
        "Some routers and internet providers don't like this one. Rejoin the call for it to work.",
        "qos dscp router";
    WindowsEffects in VoiceAdvanced: "Let Windows process your microphone",
        "Lets Windows and your sound driver change how your mic sounds",
        "It's off because it can make you sound muffled. Try it if your mic sounds worse without it.",
        "audio enhancements driver";

    // Sounds.
    SoundSet in Sounds: "Sound set", "What Kairo's sounds are played on", "", "kalimba piano marimba rhodes";
    DiscordSounds in Sounds: "Discord's sounds",
        "Downloads Discord's sounds and uses them for everything",
        "Takes about 5 MB. If you picked your own file for a sound, yours still plays.",
        "default classic notification ringtone download";
    SoundVolume in Sounds: "Event volume", "How loud messages, calls and streams sound", "", "notification sound";
    CurrentChannelSound in Sounds: "Play a sound in the chat you're reading",
        "A quiet one for each new message there", "", "current channel message notification";
    AdjustEachSound in Sounds: "Adjust each sound",
        "Change how loud each sound is. 0% turns it off", "", "mute";
    CustomSounds in Sounds: "Custom sound set",
        "Use your own sounds. Pick Custom on any sound to choose a file",
        "WAV, Ogg, Opus or MP3, up to 1 MiB. 4 seconds max, or 6 for ringtones.",
        "upload ringtone";
    SoundboardVolume in Soundboard: "Soundboard volume",
        "How loud the soundboard is, yours and everyone else's",
        "This saves to your Discord account, so it changes on your other devices too.", "";
    EntranceSound in Soundboard: "Entrance sound",
        "Plays for everyone when you join a call",
        "You need Nitro to pick one. Doesn't play in stage channels.",
        "join sound";

    // Messages.
    LinkPreviews in MessageDisplay: "Show link previews",
        "Shows the cards under links. Pictures still show either way", "", "embeds";
    CompactAvatars in MessageDisplay: "Show user avatars",
        "Small avatars next to names in Compact mode", "", "pictures";
    CollapseLong in MessageDisplay: "Collapse long messages",
        "Cuts off long messages until you press Show more", "", "fold";
    BoostGems in MessageDisplay: "Show boost gems",
        "Shows a gem in the member list next to people boosting the server", "", "";
    ShareTyping in MessageSending: "Let others see when you're typing",
        "You'll still see when they're typing", "", "typing indicator";
    ReplyPing in MessageSending: "Mention people you reply to",
        "Pings people when you reply. You can change it for each reply too", "", "ping";
    StripTracking in MessageSending: "Remove tracking from links you send",
        "The links still go to the same place",
        "Removes stuff like utm_source, fbclid and the share IDs from YouTube, Spotify and X.",
        "utm privacy";
    SplitLongMessages in MessageSending: "Split long messages",
        "Sends messages over the limit in parts, instead of making you shorten them", "", "automatic nitro";
    PeekChannels in MessageShortcuts: "Peek at channels",
        "Hold Alt over a channel or DM to see what's new",
        "It won't mark it as read.", "preview";
    ReactionDigits in MessageShortcuts: "Number keys for quick reactions",
        "Press 1 to 4 with a message's menu open to react",
        "", "emoji";
    DmSearchSwitcher in MessageShortcuts: "Search DMs with the quick switcher",
        "The search over your DMs opens the quick switcher, like Discord",
        "", "find conversation";

    // Notifications.
    Notifications in Notifications: "Show desktop notifications",
        "For new messages when Kairo isn't in front", "", "";
    NotificationText in Notifications: "Show what messages say",
        "Turn it off if people can see your screen. You'll only see who and where", "", "privacy content";
    FlashTaskbar in Notifications: "Flash the taskbar",
        "Flashes with a notification until you open Kairo",
        "", "";
    NotificationSound in NotificationSound: "Notification sound",
        "Plays a sound for new messages and pings",
        "For calls, go to Sounds.",
        "ding ping message mention sound set";

    // Language & Time.
    Language in Language: "Language", "", "", "locale";
    TimeFormat in DateTime: "Time format", "Auto uses whatever your computer uses", "", "12-hour 24-hour clock";
    ClockSeconds in DateTime: "Show seconds", "Shows seconds on message times", "", "clock";
    DateFormat in DateTime: "Date format", "Which goes first: day, month or year", "", "";

    // Accessibility.
    TextSize in Reading: "Text size in chat", "How big messages are", "", "font zoom";
    AppSize in Reading: "App size",
        "Makes everything in Kairo bigger or smaller",
        "Ctrl and + or - does the same thing. Ctrl+0 resets it.",
        "zoom scale interface ui bigger smaller";
    ScrollSpeed in Reading: "Scroll speed",
        "How far your mouse wheel scrolls", "", "wheel";
    ChatDisplay in Density: "Chat message display", "Compact puts each message on one line",
        "Some themes have their own layout and will ignore this.",
        "compact cozy irc";
    GroupSpacing in Density: "Space between message groups",
        "How much space goes between people's messages", "", "gap padding";
    ReducedMotion in Motion: "Enable Reduced Motion",
        "Less movement and fewer animations",
        "GIFs and moving themes stop too.", "";
    SyncReducedMotion in Motion: "Sync with computer setting",
        "Follows your computer's animation setting", "", "";
    SmoothScroll in Motion: "Smooth scrolling",
        "Lists glide when you use the mouse wheel",
        "Reduced motion turns this off, but you can turn it back on here.", "wheel glide";
    Animations in Animations: "Play animations", "When GIFs, stickers and emoji move", "", "gif autoplay";
    AnimateGifs in Animations: "Animate GIFs", "", "", "";
    AnimateStickers in Animations: "Animate stickers", "", "", "";
    AnimateEmoji in Animations: "Animate emoji", "", "", "";
    AnimateOther in Animations: "Animate other images", "Like avatars and banners", "", "avatar banner";

    // Appearance.
    Theme in Theme: "Theme", "", "", "colours dark light";
    Font in Font: "Your own font", "", "", "typeface custom";
    FontSmoothing in Font: "Font smoothing",
        "Smooths out the edges of letters. Restart Kairo to see it",
        "Subpixel looks sharper, Grayscale looks softer. None turns it off.",
        "antialiasing subpixel grayscale";
    ReadableText in Text: "Readable text",
        "Uses Kairo's own font for text in every theme",
        "The theme's art and colors stay.", "";
    TextGlow in Text: "Draw text glow",
        "The glow some themes put around text",
        "Turn it off if Kairo feels slow.", "";
    Submenus in Menus: "Submenus", "Open to the side, or fold down inside the menu", "", "";
    SubmenusSlide in Menus: "Slide submenus open", "Turn it off to have them open right away", "", "animation";
    DockPeople in Sidebar: "Show who's in the call under Voice Connected",
        "See who's in your call from anywhere",
        "Shows the first 8 people.", "voice users";
    BoostGoal in Sidebar: "Show boost goal",
        "Shows the server's boost progress over its channels", "", "boosts progress";
    PlainFolderIcons in Sidebar: "Use plain folder icons",
        "One colored icon for closed folders, instead of tiny server icons", "", "server list rail";
    MentionColours in Sidebar: "Color badges by ping type",
        "Turn it off to make them all red", "", "colors notifications server channel role mention";
    ActivityCards in Sidebar: "Show activity cards",
        "Shows what people are playing, above the member list",
        "", "";
    ProfileEffects in People: "Play profile effects", "The animations people put over their profiles", "", "";
    Decorations in People: "Show avatar decorations", "The frames around people's avatars", "", "";
    Nameplates in People: "Show nameplates",
        "The pictures behind names in the member list", "", "";
    MovingCosmetics in People: "Animate decorations and nameplates",
        "They move when you hover over them", "", "";
    NameStyles in People: "Show name styles", "The fonts and colors people pick for their names", "", "";
    NameColours in People: "Draw role color gradients",
        "For roles with more than one color",
        "When it's off you'll only see the first color.", "";
    ServerTags in People: "Show server tags", "The little tags next to people's names", "", "clan";
    ProfileFrames in People: "Show profile frames", "The frames people put around their profiles", "", "";
    Badges in People: "Show badges",
        "Nitro, boosting, HypeSquad and the rest",
        "", "";
    ProfileBackgrounds in People: "Show profile backgrounds",
        "The banner at the top of someone's profile",
        "", "banner";
    CardConnections in People: "Show connections on profile cards",
        "The accounts people linked, like Steam or GitHub", "", "";

    // Themes: the applied theme's own settings, then every theme's.
    ThemeContent in ThemeApplied: "Let the theme style people's profiles and media",
        "Turn it off to see profiles and pictures how people made them", "", "avatars banners";
    ThemeNotificationSounds in ThemeApplied: "Notification sounds",
        "Uses the theme's sounds for messages and calls",
        "Your volumes and Do Not Disturb still work.", "theme sound pack";
    ThemeInterfaceSounds in ThemeApplied: "Interface sounds",
        "Clicks, hovers and stuff like that. Only plays when Kairo is in front", "",
        "theme ui click hover";
    ThemeInterfaceVolume in ThemeApplied: "Interface sound volume", "How loud those are", "", "";
    ThemePerformance in ThemeMotion: "Performance",
        "How many of the theme's animations play", "",
        "full balanced light fps battery cpu animations";
    ThemeReduceMotion in ThemeMotion: "Reduce motion",
        "Stops theme animations, GIFs, emoji and stickers",
        "", "reduced accessibility";
    ThemeTransitions in ThemeMotion: "Transitions between channels",
        "The fade when you switch channels. Needs Performance on Full",
        "", "animation fade dissolve";

    // Window.
    AppIconFollowsTheme in AppIcon: "Match the app icon to the theme",
        "Themes without their own icon use Kairo's", "", "theme automatic logo";
    AppIcon in AppIcon: "Application icon", "", "", "logo";
    TrayIcon in AppIcon: "Use the application icon in the tray", "Turn it off to pick a different tray icon", "", "";
    SystemTitleBar in TitleBar: "Use the system title bar",
        "Uses your computer's normal bar instead of Kairo's", "", "decorations";
    DiscordBar in TitleBar: "Show Discord's bar",
        "The bar at the top with back, forward, inbox and help",
        "When it's off, inbox and help move next to the channel's name.", "";
    SeeThrough in SeeThrough: "See-through window",
        "Lets you see your desktop through Kairo",
        "Text and menus stay solid.", "transparent blur frosted glass acrylic mica";
    CloseToTray in Startup: "Close to tray",
        "Kairo keeps running when you close it, and so does your call",
        "To fully close it, right-click the tray icon and press Quit.", "minimize";
    OpenOnStartup in Startup: "Automatically open Kairo when your computer starts up", "", "", "autostart login";
    StartMinimized in Startup: "Start Kairo minimized", "Kairo opens in the background", "", "tray";
    MultipleWindows in Startup: "Allow multiple windows",
        "Lets you open Kairo more than once",
        "", "instances";

    // Advanced.
    GpuRendering in Performance: "Render with the GPU",
        "Much easier on your CPU, but uses about twice the RAM",
        "Helps most with GIFs, big screens and animated themes. If your GPU doesn't work, Kairo goes back to your CPU.",
        "graphics card hardware acceleration cpu";
    VoicePrime in Network: "Send packets before joining a call",
        "Can fix calls on networks that block them",
        "Joining takes a little longer. It's the same trick Discord Drover uses.",
        "drover blocked censorship";
    Proxy in Network: "Proxy", "Sends Kairo's traffic through a proxy",
        "Calls and streams don't go through it. Only use one you trust. Use socks5h:// if your network blocks Discord's addresses.",
        "socks5 http blocked";
    DeveloperMode in Developer: "Developer Mode",
        "Adds Copy ID to right-click menus",
        "", "copy id";
    DiscordLinks in Developer: "Open Discord links in Kairo",
        "discord:// links open here instead of Discord",
        "", "protocol handler";
    LogLevel in Developer: "Log level", "How much Kairo saves to its log", "", "diagnostics debug";

    // Discord.
    HiddenChannels in DiscordSync: "Show channels you can't access",
        "Shows them with a lock. You still can't open them", "", "";
    SyncReads in DiscordSync: "Mark messages read on Discord",
        "What you read here is read in Discord too", "", "ack";
    ShowIdle in DiscordSync: "Show me as idle when I'm away",
        "After 10 minutes, same as Discord",
        "", "afk status";
    HideBlocked in DiscordSync: "Hide messages from people you blocked",
        "Hides them completely, without the \"blocked message\" line", "", "";

    // Game Activity.
    ShareGame in Games: "Share the game you play",
        "This saves to your Discord account, so it changes in Discord too",
        "",
        "rich presence status playing";
    ActivityHistory in Games: later("Save activity to Discord"),
        later("Send shared games and Spotify tracks and episodes to Discord for Recent Activity."),
        later("Applies to this account on this device. Turning it off stops new reports and leaves past activity on Discord."),
        "privacy statistics history music";

    // About.
    CheckUpdates in Updates: "Check for updates", "Checks every 6 hours", "", "upgrade";
    Nightlies in Updates: "Include nightly builds", "New stuff early, but expect bugs", "", "beta prerelease";
    AutoUpdate in Updates: "Install updates automatically",
        "Installs new versions and restarts for you",
        "Never during a call or while you're writing something.",
        "auto update upgrade";

    // Kairo.
    MessageLogger in KairoMessages: "Message Logger",
        "Deleted messages stay in red, and you can see what got edited",
        "Only works on messages you saw while Kairo was open. Right-click one to remove it.",
        "deleted edited history vencord messagelogger";
    LoggerIgnoresBots in KairoMessages: "Ignore bots", "Don't keep messages bots delete", "", "";
    DeletedTag in KairoMessages: "Tag deleted pictures and files",
        "Adds (deleted) to pictures and files, since they can't turn red",
        "", "";
    HoverBar in KairoMessages: "Buttons on hover",
        "The buttons that show up when you hover over a message",
        "You can always right-click instead. Vertical layout never shows them.",
        "toolbar actions";
    ReplyTimestamps in KairoMessages: "Show reply times", "Shows when the message being replied to was sent", "", "timestamp";
    EmojiLinksAlways in KairoMessages: "Always send emoji as links",
        "Sends custom emoji and stickers as picture links, even with Nitro",
        "Without Nitro this already happens for the ones you can't use.",
        "fakenitro nitro sticker";
    ReadAllButton in KairoServerList: "Read All button",
        "Marks every server and DM as read", "",
        "mark all read unread";
    MemorySaver in KairoPerformance: "Memory saver",
        "Uses less RAM, but older channels take a second to load",
        "Keeps 15 channels ready instead of 40.",
        "ram memory usage";
    AppLinks in KairoLinks: "Open links in their apps",
        "Spotify, Steam, Zoom, Teams and Epic links skip the browser",
        "Only on Windows, and only if you have the app.",
        "spotify steam zoom teams epic browser";
    ProfilePanel in KairoLayout: "Show profiles in DMs",
        "Shows their profile on the side",
        "",
        "user panel sidebar";
    Portrait in KairoLayout: "Vertical layout",
        "For tall windows and vertical monitors",
        "Auto turns it on when the window is taller than it is wide.",
        "portrait monitor tall narrow";
    ShowUsernames in KairoPeople: "Show usernames",
        "Shows usernames next to nicknames",
        "", "nickname";
    PlatformIndicators in KairoPeople: "Platform indicators",
        "Shows if someone's on PC, web or their phone", "",
        "mobile device";
    ReadableNames in KairoPeople: "Readable name colors",
        "Fixes role colors that are too light or dark to read",
        "",
        "contrast role color";
    ConnectionIcons in KairoPeople: "Connection icons",
        "Shows icons for the accounts on someone's profile",
        "Icons Kairo doesn't have come from Google, which only sees the site's name.",
        "favicon";
    Badge in KairoPeople: "Kairo badge",
        "Other people on Kairo can see you use it",
        "It adds a few invisible characters to your About Me. Turn it off to remove them.",
        "about me";
    FixEmbeds in KairoLinks: "Fix embeds",
        "Makes X, Bluesky, TikTok, Reddit and Instagram links play in chat", "Only changes links you send. They go through FxTwitter, FixupX, FxBluesky, fxTikTok, rxddit or ddinstagram.",
        "fxtwitter embed preview twitter tiktok instagram";
    Timestamps in KairoWriting: "Timestamp tags",
        "Type {time 3pm} or {date 2026-12-20} and everyone sees it in their own time", "{time 15:30} and {time 2026-12-20 3:30pm} work too.",
        "time zone timestamp date";
    Replacements in KairoWriting: "Text replacements",
        "Swaps words when you send, like brb=be right back",
        "Put commas between them. It won't touch code.",
        "text replace shortcut";
    Keywords in KairoWriting: "Keyword alerts",
        "Pings you when someone says one of these. Put commas between them",
        "Works in every server and DM, unless you're on Do Not Disturb.",
        "keyword notify highlight";
    RelationshipAlerts in KairoPeople: "Relationship alerts",
        "Tells you when someone unfriends you", "",
        "unfriend removed friend notify";
    NotesByNames in KairoPeople: "Notes next to names",
        "Your notes on people show next to their names. Only you see them", "",
        "notes note names remember";
    CompactMenus in KairoLayout: "Compact menus",
        "Makes right-click menus shorter", "",
        "menu right click context spacing small";
    CompactBar in KairoLayout: "Compact message bar",
        "Puts emoji, GIFs and stickers in one button", "Spoiler and preview move to the + button's menu, or right-click what you're typing.",
        "composer icons buttons emoji gif sticker merge clutter";
    MemberCount in KairoPeople: "Member count",
        "Shows how many people are online and in the server", "",
        "online";
}

impl Key {
    pub fn entry(self) -> &'static Entry {
        &CATALOG[self as usize]
    }

    pub fn card(self) -> Card {
        self.entry().card
    }

    pub fn section(self) -> Section {
        self.card().section()
    }

    /// The key a NEW tag knows it by (`yapfast_core::new_tags`).
    pub fn tag(self) -> Option<&'static str> {
        match self {
            Key::CheckUpdates => Some("check-updates"),
            Key::Nightlies => Some("update-nightlies"),
            _ => None,
        }
    }
}

/// The settings on `card`, in their order.
pub fn keys(card: Card) -> impl Iterator<Item = Key> {
    CATALOG
        .iter()
        .filter(move |entry| entry.card == card)
        .map(|entry| entry.key)
}

/// Whether a search for `query` finds something described by `texts`:
/// every word of it is in one of them, whatever the case. No words find
/// nothing.
pub fn matches(query: &str, texts: &[&str]) -> bool {
    let query = query.to_lowercase();
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some()
        && words.all(|word| texts.iter().any(|text| text.to_lowercase().contains(word)))
}

/// The settings a search for `query` finds: every word of it is in the
/// setting's name, what it does, its card or page, or its search words.
pub fn found(query: &str) -> impl Iterator<Item = &'static Entry> {
    let query = query.to_owned();
    CATALOG.iter().filter(move |entry| {
        matches(
            &query,
            &[
                entry.label,
                entry.hint,
                entry.more,
                entry.words,
                entry.card.title(),
                entry.card.section().title(),
                tr(entry.label),
                tr(entry.hint),
                tr(entry.more),
                tr(entry.card.title()),
            ],
        )
    })
}

/// What a search led to, which its page shows found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Setting(Key),
    /// One of Keybinds' default shortcuts: its group (`None`, the list's
    /// own shortcut over the groups) and its place in it.
    Shortcut(Option<usize>, usize),
}

impl Found {
    /// The page it's on.
    pub fn section(self) -> Section {
        match self {
            Found::Setting(key) => key.section(),
            Found::Shortcut(..) => Section::Keybinds,
        }
    }
}

/// Something a page has that isn't a setting with a row in the table: an
/// editor, a list, a button. A search finds it and opens its page, on
/// its tab where the page has tabs.
pub struct Place {
    pub section: Section,
    pub label: &'static str,
    pub hint: &'static str,
    pub words: &'static str,
    /// Only there with a Discord account linked, outside the preview.
    pub linked: bool,
    /// The tab of Themes it's on.
    pub tab: Option<Tab>,
}

const fn place(
    section: Section,
    label: &'static str,
    hint: &'static str,
    words: &'static str,
) -> Place {
    Place {
        section,
        label,
        hint,
        words,
        linked: false,
        tab: None,
    }
}

const fn linked(place: Place) -> Place {
    Place {
        linked: true,
        ..place
    }
}

const fn on_tab(place: Place, tab: Tab) -> Place {
    Place {
        tab: Some(tab),
        ..place
    }
}

/// The places, in their pages' order.
pub const PLACES: &[Place] = &[
    linked(place(
        Section::Account,
        later("Username"),
        later("Change your Discord username."),
        "name handle rename",
    )),
    linked(place(
        Section::Account,
        later("Custom status"),
        later("The line and emoji under your name."),
        "emoji away message",
    )),
    place(
        Section::Account,
        "Sign out",
        "Sign out on this computer.",
        "log out logout switch account",
    ),
    place(
        Section::Profiles,
        later("Main profile"),
        later("Your display name, pronouns, avatar, banner and bio."),
        "about me nickname picture colour edit",
    ),
    place(
        Section::Profiles,
        later("Per-server profiles"),
        later("A name, avatar, banner and bio for one server."),
        "nickname guild edit",
    ),
    place(
        Section::ConnectedApps,
        "Connections",
        "Your Steam, Spotify, GitHub and other accounts.",
        "link twitch youtube xbox playstation reddit",
    ),
    place(
        Section::ConnectedApps,
        later("Authorized apps"),
        later("Apps and bots allowed to use your Discord account."),
        "oauth bot deauthorize permissions",
    ),
    place(
        Section::Keybinds,
        later("Custom keybinds"),
        later("Mute, deafen or talk from any app."),
        "global hotkey shortcut push to talk push to mute toggle mute toggle deafen vad",
    ),
    // Kairo: Appearance's own cards that aren't settings.
    place(
        Section::Appearance,
        "Try it",
        "Click any part of a small Kairo to change its color.",
        "live preview window colour color editor",
    ),
    place(
        Section::Appearance,
        "Custom images",
        "Use your own pictures for icons and buttons.",
        "icon picture home logo read all replace",
    ),
    on_tab(
        place(
            Section::Themes,
            later("Installed themes"),
            later("Apply, update or remove the themes you have."),
            "uninstall delete",
        ),
        Tab::Installed,
    ),
    on_tab(
        place(
            Section::Themes,
            later("Theme marketplace"),
            later("Browse themes people made and install one."),
            "download get more store",
        ),
        Tab::Marketplace,
    ),
    on_tab(
        place(
            Section::Themes,
            later("Add a theme from a URL"),
            later("Install a theme from its GitHub repository."),
            "link import",
        ),
        Tab::AddFromUrl,
    ),
    on_tab(
        place(
            Section::Themes,
            "Create a theme",
            "Make your own theme from a color or picture.",
            "custom new editor make",
        ),
        Tab::Create,
    ),
    // Kairo: About's log buttons.
    place(
        Section::About,
        "Troubleshooting",
        "Get the log for a bug report.",
        "log bug report crash yapfast.log logs",
    ),
];

/// The places a search for `query` finds, each with its place in
/// [`PLACES`].
pub fn places(query: &str) -> impl Iterator<Item = (usize, &'static Place)> {
    let query = query.to_owned();
    PLACES.iter().enumerate().filter(move |(_, place)| {
        matches(
            &query,
            &[
                place.label,
                place.hint,
                place.words,
                place.section.title(),
                tr(place.label),
                tr(place.hint),
            ],
        )
    })
}

/// What puts `key` back to its default, when it has one and isn't at it:
/// the events its own control would send. A device, a key, a file or a
/// choice with no default of its own has none.
pub fn restore(key: Key, layout: &Layout, state: &AppState) -> Vec<Event> {
    let prefs = &layout.prefs;
    let voice = &layout.voice;
    let modules = voice.voice_modules;
    let on = |value: Option<bool>| value.unwrap_or(true);
    let pref = |pref: Pref| vec![Event::Pref(pref)];
    let call = |event: Voice| vec![Event::Voice(event)];
    let look = |event: Look| vec![Event::Theme(event)];
    // A switch that's on unless turned off, and one that's off unless on.
    let back_on = |value: Option<bool>, make: fn(bool) -> Pref| {
        if on(value) {
            Vec::new()
        } else {
            pref(make(true))
        }
    };
    let back_off = |value: bool, make: fn(bool) -> Pref| {
        if value { pref(make(false)) } else { Vec::new() }
    };
    let cosmetics = prefs.cosmetics();
    let stock = yapfast_core::application::Cosmetics::default();
    let cosmetic = |now: bool, stock: bool, which: Cosmetic| {
        if now == stock {
            Vec::new()
        } else {
            look(Look::Profile(which, stock))
        }
    };
    let animated = |kind: AnimationKind| {
        if kind.enabled(prefs) {
            Vec::new()
        } else {
            pref(Pref::AnimateKind(kind, true))
        }
    };
    // Kairo's switches, back to as a new install has them.
    let kairo_back = |which: Switch| {
        let stock = Kairo::default().get(which);
        if layout.kairo.get(which) == stock {
            Vec::new()
        } else {
            pref(Pref::Kairo(which, stock))
        }
    };
    match key {
        Key::MicrophoneVolume if voice.microphone_volume.unwrap_or(100) != 100 => {
            call(Voice::Volume(true, 100, true))
        }
        Key::SpeakerVolume if voice.speaker_volume.unwrap_or(100) != 100 => {
            call(Voice::Volume(false, 100, true))
        }
        Key::InputMode if voice.input_mode != InputMode::VoiceActivity => {
            call(Voice::InputMode(false))
        }
        Key::InputSensitivity
            if voice
                .input_sensitivity
                .is_some_and(|at| at != DEFAULT_SENSITIVITY as i32) =>
        {
            call(Voice::Sensitivity(
                (DEFAULT_SENSITIVITY as i32 + 80) as u32,
                true,
            ))
        }
        Key::PushToTalkDelay
            if voice
                .push_to_talk_release_delay
                .is_some_and(|delay| delay != DEFAULT_RELEASE_DELAY) =>
        {
            call(Voice::TalkDelay(DEFAULT_RELEASE_DELAY, true))
        }
        Key::UnmuteOnJoin if !on(layout.unmute_on_join) => call(Voice::UnmuteOnJoin(true)),
        Key::NoiseSuppression if voice.noise_suppression != Suppressor::default() => {
            call(Voice::Noise(0))
        }
        Key::NoiseStrength if voice.noise_strength != Strength::default() => {
            call(Voice::Strength(1))
        }
        Key::LevelVoice if !on(voice.level_voice) => call(Voice::LevelVoice(true)),
        Key::RoomEcho if voice.reduce_room_echo => call(Voice::Dereverb(false)),
        Key::GpuEncoding => back_on(voice.gpu_encoding, Pref::GpuEncoding),
        Key::LivePreview => back_off(voice.enhanced_live_preview, Pref::EnhancedLivePreview),
        Key::HideShareCursor => back_off(voice.hide_share_cursor, Pref::HideShareCursor),
        Key::RawMicrophone if modules.raw => call(Voice::RawMicrophone(false)),
        Key::StereoMicrophone if modules.stereo => call(Voice::StereoMicrophone(false)),
        Key::Bitrate if modules.bitrate_kbps != DEFAULT_KBPS => {
            call(Voice::Bitrate(DEFAULT_KBPS - LEAST_KBPS, true))
        }
        Key::ConstantBitrate if modules.constant_bitrate => call(Voice::ConstantBitrate(false)),
        Key::MicrophoneBoost if modules.boost_db != 0.0 => call(Voice::Boost(0, true)),
        Key::PacketPriority if voice.discord_voice_qos => call(Voice::DiscordVoiceQos(false)),
        Key::WindowsEffects if voice.windows_microphone_effects => {
            call(Voice::WindowsEffects(false))
        }
        Key::SoundVolume if voice.sound_volume.unwrap_or(100) != 100 => {
            pref(Pref::SoundVolume(100, true))
        }
        Key::CurrentChannelSound => {
            back_off(prefs.sound_in_current_channel, Pref::SoundInCurrentChannel)
        }
        Key::AdjustEachSound => back_off(voice.adjust_each_sound, Pref::AdjustEach),
        Key::LinkPreviews => back_on(prefs.link_previews, Pref::LinkPreviews),
        Key::CompactAvatars => back_off(prefs.display_compact_avatars, Pref::CompactAvatars),
        Key::CollapseLong => back_off(layout.collapse_long, Pref::CollapseLong),
        Key::BoostGems => back_on(prefs.boost_gems, Pref::BoostGems),
        Key::ShareTyping => back_on(prefs.share_typing, Pref::ShareTyping),
        Key::ReplyPing => back_on(prefs.reply_ping, Pref::ReplyPing),
        Key::StripTracking => back_on(prefs.strip_tracking, Pref::StripTracking),
        Key::SplitLongMessages => back_off(prefs.split_long_messages, Pref::SplitLongMessages),
        Key::PeekChannels => back_off(layout.peek_channels, Pref::PeekChannels),
        Key::ReactionDigits => back_off(layout.reaction_digits, Pref::ReactionDigits),
        Key::DmSearchSwitcher => back_off(layout.dm_search_switcher, Pref::DmSearchSwitcher),
        Key::Notifications => back_on(prefs.notifications, Pref::Notifications),
        Key::NotificationText => back_on(prefs.notification_text, Pref::NotificationText),
        Key::FlashTaskbar => back_on(prefs.flash_taskbar, Pref::FlashTaskbar),
        Key::TimeFormat if prefs.twelve_hour_clock.is_some() => pref(Pref::TimeFormat(None)),
        Key::ClockSeconds => back_off(prefs.clock_seconds, Pref::Seconds),
        Key::TextSize if prefs.text_px() != DEFAULT_TEXT_SIZE => vec![
            Event::Pref(Pref::TextPx(DEFAULT_TEXT_SIZE)),
            Event::Pref(Pref::KeepTextPx),
        ],
        Key::ScrollSpeed if prefs.scroll_speed() != 100 => SCROLL_SPEEDS
            .iter()
            .position(|&speed| speed == 100)
            .map(|index| Event::Pref(Pref::ScrollSpeed(index)))
            .into_iter()
            .collect(),
        // Default sets the spacing back to the display's own, as Discord's
        // client does.
        Key::ChatDisplay => back_off(prefs.message_display_compact, Pref::CompactDisplay),
        Key::GroupSpacing if prefs.group_spacing().is_some() => pref(Pref::GroupSpacing(None)),
        Key::ReducedMotion => back_off(layout.reduce_motion, Pref::ReducedMotion),
        Key::SyncReducedMotion => back_off(layout.sync_reduced_motion, Pref::SyncReducedMotion),
        Key::SmoothScroll if layout.smooth_scroll.is_some() => pref(Pref::SmoothScroll(None)),
        Key::Animations if prefs.animate != Animate::default() => pref(Pref::Animate(0)),
        Key::AnimateGifs => animated(AnimationKind::Gif),
        Key::AnimateStickers => animated(AnimationKind::Sticker),
        Key::AnimateEmoji => animated(AnimationKind::Emoji),
        Key::AnimateOther => animated(AnimationKind::Other),
        Key::ReadableText if layout.readable_text => look(Look::ReadableText(false)),
        Key::TextGlow if !on(prefs.text_glow) => look(Look::TextGlow(true)),
        Key::Submenus if crate::menus::folds(layout) => pref(Pref::SubmenusBeside(true)),
        Key::SubmenusSlide => back_on(layout.submenus_slide, Pref::SubmenusSlide),
        Key::DockPeople if layout.dock_people => call(Voice::DockPeople(false)),
        Key::BoostGoal => back_on(prefs.boost_goal, Pref::BoostGoal),
        Key::PlainFolderIcons => back_off(prefs.plain_folder_icons, Pref::PlainFolderIcons),
        Key::MentionColours => back_on(prefs.mention_colours, Pref::MentionColours),
        Key::ActivityCards if state.activity_cards_hidden => {
            look(Look::Profile(Cosmetic::MemberActivity, true))
        }
        Key::ProfileEffects => cosmetic(cosmetics.effects, stock.effects, Cosmetic::Effects),
        Key::Decorations => cosmetic(
            cosmetics.decorations,
            stock.decorations,
            Cosmetic::Decorations,
        ),
        Key::Nameplates => cosmetic(on(prefs.nameplates), true, Cosmetic::Nameplates),
        Key::MovingCosmetics => cosmetic(cosmetics.moving, stock.moving, Cosmetic::Moving),
        Key::NameStyles => cosmetic(
            cosmetics.name_styles,
            stock.name_styles,
            Cosmetic::NameStyles,
        ),
        Key::NameColours => cosmetic(
            cosmetics.name_colours,
            stock.name_colours,
            Cosmetic::NameColours,
        ),
        Key::ServerTags => cosmetic(
            cosmetics.server_tags,
            stock.server_tags,
            Cosmetic::ServerTags,
        ),
        Key::ProfileFrames => cosmetic(cosmetics.frames, stock.frames, Cosmetic::Frames),
        Key::Badges => cosmetic(cosmetics.badges, stock.badges, Cosmetic::Badges),
        Key::ProfileBackgrounds => {
            cosmetic(cosmetics.background, stock.background, Cosmetic::Background)
        }
        Key::CardConnections if prefs.card_connections => look(Look::CardConnections(false)),
        // The applied theme's own settings are kept per theme: no one
        // default to go back to.
        Key::ThemePerformance if layout.theme_performance != Performance::default() => {
            look(Look::Performance(Performance::default().index()))
        }
        Key::ThemeReduceMotion => back_off(layout.reduce_motion, Pref::ReducedMotion),
        Key::ThemeTransitions if layout.theme_transitions => look(Look::ThemeTransitions(false)),
        Key::AppIconFollowsTheme if prefs.application_icon_follows_theme() => {
            vec![Event::DesktopIcon(DesktopIcon::FollowTheme(false))]
        }
        Key::DiscordBar => back_on(layout.discord_bar, Pref::DiscordBar),
        Key::CloseToTray => back_on(prefs.close_to_tray, Pref::CloseToTray),
        Key::MultipleWindows => back_off(prefs.multiple_windows, Pref::MultipleWindows),
        Key::DeveloperMode => back_off(layout.developer_mode, Pref::DeveloperMode),
        Key::HiddenChannels => back_off(prefs.show_hidden_channels, Pref::ShowHiddenChannels),
        Key::SyncReads => back_on(prefs.sync_discord_reads, Pref::SyncReads),
        Key::ActivityHistory => state
            .discord_user
            .as_ref()
            .filter(|user| prefs.discord_activity_history.contains(*user))
            .map(|user| {
                vec![Event::Game(super::pages::GameEvent::History(
                    user.clone(),
                    false,
                ))]
            })
            .unwrap_or_default(),
        Key::ShowIdle => back_on(prefs.show_idle, Pref::ShowIdle),
        Key::HideBlocked => back_off(layout.hide_blocked, Pref::HideBlocked),
        Key::AutoUpdate => kairo_back(Switch::AutoUpdate),
        Key::NotificationSound => kairo_back(Switch::NotificationSound),
        Key::MessageLogger => kairo_back(Switch::MessageLogger),
        Key::LoggerIgnoresBots => kairo_back(Switch::LoggerIgnoresBots),
        Key::DeletedTag => kairo_back(Switch::DeletedTag),
        Key::HoverBar => kairo_back(Switch::HoverBar),
        Key::ReplyTimestamps => kairo_back(Switch::ReplyTimestamps),
        Key::EmojiLinksAlways => kairo_back(Switch::EmojiLinksAlways),
        Key::ReadAllButton => kairo_back(Switch::ReadAllButton),
        Key::MemorySaver => kairo_back(Switch::MemorySaver),
        Key::AppLinks => kairo_back(Switch::AppLinks),
        Key::ProfilePanel if layout.profile_panel_hidden => pref(Pref::ProfilePanel(true)),
        Key::Portrait if layout.kairo.portrait != Portrait::default() => {
            pref(Pref::Portrait(Portrait::default()))
        }
        Key::ShowUsernames => kairo_back(Switch::ShowUsernames),
        Key::PlatformIndicators => kairo_back(Switch::PlatformIndicators),
        Key::ReadableNames => kairo_back(Switch::ReadableNames),
        Key::ConnectionIcons => kairo_back(Switch::ConnectionIcons),
        Key::MemberCount => kairo_back(Switch::MemberCount),
        Key::CompactBar => kairo_back(Switch::CompactBar),
        Key::CompactMenus => kairo_back(Switch::CompactMenus),
        Key::NotesByNames => kairo_back(Switch::NotesByNames),
        Key::RelationshipAlerts => kairo_back(Switch::RelationshipAlerts),
        Key::Timestamps => kairo_back(Switch::Timestamps),
        Key::FixEmbeds => kairo_back(Switch::FixEmbeds),
        // The Kairo badge is a mark on this account's About Me on Discord,
        // which a card's Reset doesn't change: only its own switch does.
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_at_its_own_place_in_the_table() {
        for (place, entry) in CATALOG.iter().enumerate() {
            assert_eq!(entry.key as usize, place, "{:?}", entry.key);
            assert!(!entry.label.is_empty(), "{:?}", entry.key);
        }
    }

    /// Every key the core tags has a setting that carries its tag.
    #[test]
    fn every_tagged_setting_has_its_tag() {
        for tag in &yapfast_core::new_tags::NEW {
            assert!(
                CATALOG.iter().any(|entry| entry.key.tag() == Some(tag.key)),
                "{}",
                tag.key
            );
        }
    }

    #[test]
    fn a_search_finds_settings_by_their_words_card_and_page() {
        let labels = |query: &str| -> Vec<&str> { found(query).map(|entry| entry.label).collect() };
        assert_eq!(labels("room echo"), ["Take out your room's echo"]);
        assert!(labels("ptt").contains(&"Push to talk keybind"));
        assert!(labels("noise").contains(&"Noise suppression strength"));
        // A card's title finds its settings, and so does a page's.
        assert!(labels("soundboard").contains(&"Entrance sound"));
        assert!(labels("accessibility").contains(&"Scroll speed"));
        assert!(labels("  ").is_empty());
        assert!(labels("no such setting").is_empty());
    }

    #[test]
    fn a_hint_fits_on_a_line_or_two() {
        for entry in CATALOG {
            assert!(
                entry.hint.len() <= 100,
                "{:?}'s hint is {} long; put the rest behind its info button",
                entry.key,
                entry.hint.len()
            );
        }
    }

    #[test]
    fn resetting_icon_matching_restores_the_switch() {
        let mut layout = Layout::default();
        layout.prefs.application_icon_follows_theme = Some(true);
        assert!(matches!(
            restore(Key::AppIconFollowsTheme, &layout, &AppState::default()).as_slice(),
            [Event::DesktopIcon(DesktopIcon::FollowTheme(false))]
        ));
    }

    #[test]
    fn history_reset_only_applies_to_the_account_that_opted_in() {
        let mut layout = Layout::default();
        let mut state = AppState::default();
        state.discord_user = Some("7".into());
        assert!(restore(Key::ActivityHistory, &layout, &state).is_empty());
        std::sync::Arc::make_mut(&mut layout.prefs.discord_activity_history).insert("7".into());
        assert!(matches!(
            restore(Key::ActivityHistory, &layout, &state).as_slice(),
            [Event::Game(super::super::pages::GameEvent::History(user, false))] if user == "7"
        ));
        state.discord_user = Some("8".into());
        assert!(restore(Key::ActivityHistory, &layout, &state).is_empty());
    }

    #[test]
    fn a_setting_at_its_default_has_nothing_to_put_back() {
        let layout = Layout::default();
        let state = AppState::default();
        for entry in CATALOG {
            assert!(
                restore(entry.key, &layout, &state).is_empty(),
                "{:?}",
                entry.key
            );
        }
    }
}
