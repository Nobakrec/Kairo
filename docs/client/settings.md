# Settings

Settings (`settings/`) is a card over the window dimmed by 70%, 72 px in
from its
edges and at most 1400 px wide, centred; on its left, on the chat's ground, the account with Edit Profile,
a search (see [Search](#search)), the sections under
Account, Kairo, Experience, Look and feel, and System (Profiles, Discord, Game
Activity and Connected Apps only outside the preview, and Profiles only
with Discord linked), and which build this is, which a click copies; on
the right the section's title and the close button over its page, a
column at most 696 px wide that starts at its top for each section. The
title is the page's only one: a page starts with its first card. The
account card's gear opens it on the section it last showed (My Account at
first), a device menu's Voice Settings on Voice & Video. Edit Profile
closes it under the profile editor. Escape closes an open dropdown, then the
username dialog, then stops recording a key, then Settings; so does a click
outside or the close button.

It's a screen on the contract in [Screens](structure.md#screens): its
state (`Settings`)
lives in the app's slot only while it's open, and closing it lets go of
the theme being edited, the camera being tried, the gate's meter and the
recording. Each change is kept at once in
`layout.json` under its own key (`layout::Prefs` and
`layout::Voice` read them) and handed to the core.

## Streamer mode

Screen sharing turns streamer mode on by default. When detection of capture
programs is enabled, the window checks the configured process names before
its first frame and every three seconds after that. Separate program names
with commas. The field keeps spaces and a trailing comma as you type.
Detection uses the trimmed, nonempty names. To cover the time
between checks, turn streamer mode on by hand before starting a recording.

Messages, display names, avatars, statuses and servers stay visible by
default. Each has its own switch. **Messages** covers both chat layouts,
including quotes, the reply bar, edits, deletion confirmations, polls,
embeds, files and media. It also covers copies in search, pins, the inbox,
message requests, forums and thread previews. The input for a new draft
stays visible. **Invite links** works even with Messages off. Where a
preview or edit has only plain text, an invite covers the whole snippet
or field. Each part of an embed gets the same protection, including
the description and individual fields, where mentions arrive as plain
names. **Display names** covers the author separately
from the message, as well as names in people lists and calls. Plain
previews containing `@` are covered in full because they no longer
distinguish mentions from other text.

Resting the pointer on covered content reveals it by default, except at
Redacted. For opaque covers that stay in place, choose Redacted and leave
pointer reveal for Redacted off.

## Cards and rows

A page is a column of cards (`form::section`, 24 px apart): a title in
sentence case over a raised, bordered box whose rows a hairline divides.
Every setting is one row (`form::setting`): its name and a hint of a line
or two on the left, its control at the row's end (a switch, a dropdown,
a slider with its value beside it), and anything wider under them
(`below`). A switch's whole row is a click.

- A longer explanation sits behind the info button beside the name, one
  open at a time (`Settings::more`), so a row's height doesn't depend on
  how much there is to say.
- A setting that depends on another stays where it is and rests: its name
  greys, its control takes no click, and the reason takes the hint's place
  ("Noise suppression is off."), so the page doesn't jump as a switch
  flips. What a switch opens still shows only while it's on: Input's
  sensitivity or push to talk's key and delay, each sound's volume and
  file, the tray's own icons.
- A card whose settings aren't all at their defaults has Reset at its
  title's end, which puts back that card's settings alone
  (`catalog::restore`; a device, a font, a theme or what the applied
  theme keeps for itself has no default and stays).
- Voice & Video's Advanced and Advanced's Network are folded: the title
  is a button with a chevron, and a dot beside it says something inside
  isn't at its default. What's open is kept while Settings is
  (`Settings::folds`).
- In a build with Matrix, a setting only Discord calls use has a
  "Discord" badge after its name. A build without Matrix shows none.

`settings/catalog.rs` lists every setting once (`catalog!`): its key
(`Key`), the card it's on (`Card`, which names its page), its name, hint,
longer explanation and extra search words. A page draws a row from its
key (`Page::row`, `Page::switch`, `Page::flip`), so the words, the NEW
tag (`Key::tag`), the search and Reset all read the same table. Adding a
setting is a line there, a row on its page and, where it has a default,
an arm in `restore`.

## Search

The search box finds settings as well as pages. Each word typed has to be
in a setting's name, hint, explanation, search words, card or page
(`catalog::found`). While there's a query the page shows "Search
results": the matching settings grouped by page, each with its card as a
badge, and the list on the left keeps the pages that hold one. Settings
this build, desktop or account has no row for are left out
(`Page::offers`). A click on a result (`Event::Jump`) opens its page,
unfolds its card, scrolls to its row and tints it until another page
shows; the row's place is read from the laid-out page by a widget
operation (`Find`), then scrolled to (`Event::Reveal`). A setting on
Themes opens it on Installed, where its settings are.

Two more kinds of result sit under their pages:

- Keybinds' default shortcuts, found by name or by keys ("ctrl k",
  `keybinds::shortcuts_found`), each with its keys as keycaps and its
  group as a badge. A click opens Keybinds at the shortcut's row, tinted
  like a setting's (`Found::Shortcut`).
- Places (`catalog::PLACES`): what a page has that isn't a setting, such
  as Sign out, the username, the main profile, connections, authorized
  apps, custom keybinds and Themes' tabs. A click opens the page
  (`Event::Place`), on its tab for Themes, with nothing tinted. A place
  that needs a Discord account shows only with one linked.

Profiles' fields and the lists on Connected Apps aren't searched: a
place leads to the page and no further.

## Pages

- My account (`pages/`, a file a page, with the preferences' changes in
  its `mod.rs`), two cards. Account: who's signed in with Edit profile,
  the Discord username with Edit, which opens Discord's "Change your
  username" dialog over Settings (see
  [Changing one's username](../discord/people.md#changing-ones-username)),
  and the custom status. This device: where the login is kept, Reconnect
  while offline (which asks the linked Discord gateway to retry within
  its rate limits), and Sign out (Back to sign in in the preview). Clicking
  the account's avatar opens it in the image viewer. Switching Discord
  accounts keeps unsent text, replies and staged files per account for
  this run.
- Profiles (`pages/profiles.rs`, the form in `profile/editor/page.rs`), as
  Discord's page: a Main Profile tab and a Per-server Profiles tab with a
  dropdown of the account's servers, each outlined field under its heading with the
  card it makes beside it as a preview, and the bar that asks to save over its foot
  (it shakes, and the page stays, when a tab, a server, another section, Close
  or Escape would lose what's written). It opens the core's profile editor
  in its page form (`ProfileEditor::page`), which a server's Edit server
  profile menu entry asks for too (`Request::OpenSettings`); the card's Edit
  Profile still opens the card editor over the window. See
  [Editing one's server profile](../discord/people.md#editing-ones-server-profile).
- Kairo (`pages/kairo.rs`, the switches in `crate::kairo`): every setting
  Kairo adds, in cards as the other pages have them, each a line in the
  catalog (so the search finds it and a card's Reset puts it back), kept
  in `layout.json` under `kairo`. Messages: Message Logger (which lets go
  of a message a proxy bot such as Tupperbox or PluralKit took down after
  reposting it as a webhook, so each proxied message shows once), Ignore
  bots and Tag deleted pictures and files (both resting while the logger
  is off), Buttons on hover (off, or in the vertical layout, a message's
  quick reactions and actions come by its right click, so they never cover
  its text; `message::hover_bar`), Show reply times and Always send emoji
  as links. The logger keeps a message's first version and its newest
  edits, `message_log::MOST_EDITS` in all, and with Ignore bots skips bots'
  edits as well as their deletions; a message with earlier versions shows
  them over its text, so in Compact its first line starts under the name.
  Server list: Read All button, on by default, a short pill under the
  rail's home tile that marks every unread server channel, thread and DM
  read (`Action::MarkAllRead`; the acks go to Discord in batches).
  Performance: Memory saver. Links: Open links in their apps
  (`yapfast_core::links::app_link`) and Fix embeds, on by default, which
  sends links to posts on X, Bluesky, TikTok, Reddit and Instagram through
  FixupX or FxTwitter, FxBluesky, fxTikTok, rxddit and ddinstagram
  (`links::with_fixed_embeds`, after the tracker strip). Layout: Show profiles in DMs
  (`profile_panel_hidden`, as the header's button keeps it) and Vertical
  layout, a dropdown of Off, Auto (the window taller than wide) and Always
  (`kairo::fit_portrait`): a narrower channel list, the member list and a
  DM's profile closed until the header opens them, for this run only.
  People: Show usernames, Platform indicators, Readable name colours (on
  by default, which shades a role colour, hue and fade kept, until it reads
  at 4.5:1 on the conversation's ground, in the timeline and every list;
  `people::readable_name_colour`), Connection icons (a connection whose
  service Kairo draws an icon for shows it, as Yapfast does; a personal
  site, and any other service, its site's favicon from Google's favicon
  service, asked only for the site; `profile::connection_icon`), Kairo
  badge, Member count and Relationship alerts (on: a notification when a
  friend is no longer one and this account didn't end it from Kairo in the
  last two minutes; `yapfast_discord::kairo_friends`). Kairo badge, off by default, puts
  `kairo_mark::MARK`, three invisible characters, at the end of this
  account's About Me (`Action::KairoMark`, which reads the main profile and
  saves its bio) and takes it off again when switched off, with why under
  it when it couldn't (an About Me too full for it); a card's Reset never
  changes it. A profile whose About Me has the mark shows a Kairo badge,
  Kairo's logo in the accent saying "Uses Kairo", before Discord's badges,
  and its bio never shows the mark; `kairo-badges.json` in Kairo's
  repository, read once a start from GitHub
  (`theme_remote::kairo_badge_list`), gives people by Discord id badges of
  their own instead (`{"users": {"<id>": ["Kairo Developer"]}}`, at most
  four, 40 characters each). Writing: Text replacements (`word=text`
  pairs, comma-separated, a word swapped only where it stands alone and
  never in code), Timestamp tags (`{time 3pm}`, `{time 15:30}`,
  `{time 2026-12-20 3:30pm}` and `{date 2026-12-20}` sent as Discord's
  `<t:...>` in this computer's time; both `yapfast_core::kairo_text`, in
  `outgoing_body`) and Keyword alerts (comma-separated words that notify
  as a mention when they stand alone in someone else's message, unless on
  Do Not Disturb; `yapfast_discord::kairo_words`, in the tracker's
  `notifies`). The words are kept under `kairo_text`. A new Kairo setting goes here, in
  the catalog under its card, not on the page of the same subject.
- Voice & Video (`voice.rs`), five cards in the order a call needs them.
  Devices: the microphone and speakers, each a dropdown of the devices the
  core lists (listed again as the page shows, and by Refresh devices at
  the card's title), each with its volume under it, which plays while
  dragged and is kept when let go; then Discord's mic test (Let's check),
  whose notches light to the microphone's level as the gate's meter hears
  it the whole time the page shows, so a working microphone is seen
  before anything plays; the test runs the meter with playback, with
  Discord's captions (read as they're drawn), and the call's deafening
  while it runs (see [Voice](../voice.md#microphone-test)).
  Input: the input mode, Voice activity or Push to talk, as two choices in
  a row; under it either the gate's sensitivity over the microphone's
  level as the gate hears it (read as it's drawn, twenty times a second,
  only while it shows) or push to talk's keybind and release delay; and
  joining unmuted. Voice processing: noise suppression and its strength,
  evening out the voice and the room's echo, which rest, saying why, while
  the microphone goes out raw or in stereo. Video and streams: the camera
  and its preview, filmed only while Test video is on (`camera:settings`
  among the window's video sources, at 400 by 225), Encode streams with
  the GPU and Enhanced live preview quality, which lifts the local
  preview's 720p and 30 fps caps for the next stream, up to its own size
  and frame rate. Hide cursor when sharing leaves the pointer out of
  shared screens and windows from the next stream on. It's off by default.
  Advanced, folded: the voice modules (raw, stereo,
  bitrate, constant bitrate and boost; see
  [Voice modules](../discord/voice.md#voice-modules)), high packet
  priority and, on Windows, Windows' own effects. Where no global key works
  (the root crate's `keybinds` says why), the window's own key events
  hold it while the window has the focus: an event
  filter hands each key's scan code to the root crate with no message.
  What the watcher tells of where keybinds work comes from its thread as
  a message (`Message::Keybinds`), kept by the root (`keybinds.rs`) for
  the note under the key whether Settings show or not.
  Record keybind records it as the Keybinds page records one (below).
- Keybinds (`keybinds.rs`), as Discord's page: a Custom keybinds card
  with Add a Keybind at its title's end, and each keybind in a row with its action
  (Discord's six), its recorded keys and an inline Record/Stop button, a
  delete button and an enable switch, with Discord's words for what the
  action does under it. Disabling keeps the recorded keys but removes the
  binding from the watcher. Each row also says what the desktop gave it
  while the desktop runs them; over them, where keybinds work. Recording takes the keys pressed
  together, wherever the keys are, up to four, showing them as they're
  pressed, and ends once they're all up again (or the focus goes);
  Escape, pressed first, stops without changing anything; on Windows
  Mouse 4 and 5 record too. Each key is its scan code as winit gives it
  (iced's key codes are winit's by name), its name and its keysym, as the
  core's `keybinds::Key` keeps it, and the keybinds are kept in
  `layout.json` as `keybinds`. While one records, keybinds rest (the root
  crate's `pause`). The root crate's watcher watches push to talk's and
  the page's as one list, started again as they change; a toggle's press
  comes as a message and mutes, deafens or switches the input mode as
  its button does. [Keybinds](../keybinds.md) has the rest.
  Default keybinds follows, as Discord's list (the groups in
  `assets/keybinds/default.json`, its words and order, keeping those the
  app has): the shortcut-list key in a card of
  its own, then Messages, Navigation, Chat, Voice and Video, and
  Miscellaneous. Each group is a card (`form::section`) of rows, labels on
  the left and individual keycaps on the right; alternative chords stack
  vertically. The search finds them (see [Search](#search)).
  Ctrl+/ opens this page from the workspace, where Discord opens a dialog
  with the same list. These shortcuts run through `shortcuts.rs`, which
  matches that file's bindings, only in the focused window, including when
  a text field captures the key (but Ctrl+E a field took stays the
  field's, which opens the picker for it); chat actions wait while a dialog takes keys,
  and all built-ins rest while recording.
- Messages: a message preview using the chosen clock and text size, then
  three cards. Display: link previews (hidden ones leave "A card, hidden
  while link previews are off." where a card was the whole message),
  Discord's Show user avatars (`display_compact_avatars`, off), which
  only Compact uses, so in Default it rests on with Discord's note saying
  where Compact is, long messages folding and boost gems in the member
  list. Sending: sharing
  that this account types (off, the core's typing commands go nowhere),
  mentioning those replied to, tracking taken out of links and splitting
  [long Discord drafts](writing.md) (`split_long_messages`, off). Shortcuts:
  peeking at channels, number keys for quick reactions and the DM list's
  box opening the quick switcher.
- Language & Time (`pages/language_time.rs`): Kairo is in English only. Time
  format offers Auto, 12-hour and 24-hour.
  Auto is the default when `twelve_hour_clock` is unset in `layout.json`.
  It reads the system's format once (`system_clock.rs`): GNOME's `clock-format` or
  Cinnamon's `clock-use-24h`, else the locale's time format on Linux, the
  user locale's short time on Windows and macOS. A Show seconds switch
  follows. Date Format shows the language's default order until the user
  picks one. English defaults to month first with a 12-hour clock and day
  first with a 24-hour clock. Changes apply immediately.
- Accessibility (`pages/accessibility.rs`), laid out as Discord's page
  with the parts Yapfast has: a preview of two messages at the text size,
  then the Reading card's text size in chat, a slider that stops only at
  Discord's sizes (12, 14, 15, 16, 18, 20 and 24 px, labelled under it),
  which the timeline's text and names take, their lines 1.3 times the
  text where that's more than the 19.5 px (names 20 px) they keep up to
  15 px (`message::line_height`), kept as `chat_text_size` when it's let
  go. 15 px is the default, as Messages' Default was, where Discord's is
  16; a layout from before keeps its Small (14), Default or Large (18)
  from `text_size`. Then Kairo's App size: Smaller, Reset to 100% and
  Bigger under it, the zoom Ctrl with +, - and 0 steps
  (`shell::Event::ZoomStep`), its level shown a moment each time. Then
  Scroll speed, which Discord's client hasn't: how
  far the mouse wheel or touchpad moves lists and message fields. Its slider
  stops at 25%, 50%, 100%, 150%, 200%, 250%, and 300%
  (`flick::set_scroll_speed`), defaults to 100%, and is kept as `scroll_speed`.
  Then Discord's Visual density card: Chat message display, Default or
  Compact (`message_display_compact`, off as Discord's; the layout is in
  [the timeline](timeline.md)), and Space between message groups, a
  slider that stops only at Discord's 0, 4, 8, 16 and 24 px, unset until
  moved (`message_group_spacing`) and then the display's own, 16 px in
  Default and none in Compact; choosing a display unsets it again, as
  Discord's client does. A theme that lays messages out itself (a log,
  bubbles or cards) keeps its layout, and the display's hint says so.
  Then the Motion card: Enable Reduced Motion, the
  `reduce_motion` the Themes page's switch keeps too, which skips the
  brief crossfade when applying a different theme, stills installed
  themes' animations, effects, hover motion and transitions
  ([themes](../themes.md)), opens and closes popups, toasts, submenus and
  plugins' folded panes at once, holds the typing dots, a ringing call's
  ring and plugins' moving words still, turns Smooth
  scrolling off and, as Discord's client overrides its
  animation settings, GIFs, emoji and stickers (`animate_stilled`), with
  Discord's note under their choice, until they're chosen again or
  reduced motion goes; Sync with computer setting (`sync_reduced_motion`,
  off by default, where Discord's is on), which follows what the desktop
  asks for (the root crate's `motion.rs`: the portal's
  `enable-animations`, or KDE's animation speed at 0, on Linux, "Show
  animations in Windows" there), read as the window opens and each time
  it takes the focus; turning it off keeps what the desktop said, and
  choosing reduced motion stops it; Smooth scrolling (`smooth_scroll`),
  whether the wheel's notches glide, which is on unless motion is reduced
  until it's chosen otherwise. The Moving pictures card's Play
  animations dropdown sets playback
  to while Yapfast is focused, always, never, or while the pointer is over
  the image in a focused window (`animate`). On hover shows a still frame outside the image.
  GIFs, stickers, emoji and other images (such as avatars and profile banners)
  have independent switches, all enabled by default. Timed profile effects
  use the whole profile card as their hover area. Discord's UI density, Color &
  Contrast, Always underline links and Minimum notification duration aren't
  there; its Display Name Styles is Appearance's Show name styles.
- Notifications: desktop notifications, what they show of a message and,
  on Windows, the taskbar's flash; then Kairo's Sound card: Notification
  sound (on unless turned off; off silences the message and mention
  sounds, not calls) and, while on, the sound set's dropdown (the Sounds
  page's row) and the message's and mention's rows from Sounds, with
  their menus and play buttons, and a way to turn on one's own sound
  files.
- Sounds (`pages/sounds.rs`) has a dropdown for the sound set, which plays
  a sound when chosen. Discord's sounds, the row under it, has Download,
  which fetches them and makes them the sound set, all or nothing, and goes
  on if Settings close; the dropdown then has Discord too, and the button is
  Remove, which goes back to the instrument chosen before
  ([voice.md](../voice.md#sounds)). Then come Event volume, a sound for
  messages in the conversation in front (off until turned on), each sound's
  own volume with its play button, and Custom sound set, off until turned
  on. With it on, the incoming and outgoing DM call tones and each sound get
  a menu: Default (the theme's sound, the set's or the call tone), Custom to
  pick a file, and Uploaded file once one is picked, with a button to remove
  it. The files are WAV, Ogg, Opus or MP3, up to 1 MiB and four seconds, six
  for call tones, kept decoded on this device and read as they play;
  turning the switch off keeps them and the choices. With Discord
  linked, a Soundboard card follows: the soundboard's volume (Discord
  keeps it; the slider follows a drag and what it's left at is sent) and
  the entrance sound for every server or one (Choose, with Nitro, opens
  the sounds Discord has as the call's soundboard does,
  `soundboard::sound_board`, a click choosing one). Opening Sounds asks
  Discord for its sounds.
- Advanced (`pages/advanced.rs`). Performance has the renderer's switch:
  while it differs from the renderer drawing, when it takes effect and
  Restart Yapfast. Network, folded, for places where Discord is blocked,
  says first that it's off Discord's own path: sending packets before
  joining a call, as Discord Drover does (the packets in hex, a packet of
  the person's own, and the wait, applying from the next call), and a
  proxy for Discord's HTTPS, WebSockets and captchas (`http://`,
  `socks5://` or `socks5h://`, kept as `network` in `layout.json`), which
  takes a restart and shows Restart Yapfast until then; see
  [Voice](../discord/voice.md) and [linking](../discord/README.md#account-linking).
  Developer has Developer Mode, Open Discord links in Yapfast (outside
  the preview) and the log's level; the Log card under it shows the log
  with Copy and Clear.
- Appearance (`appearance.rs`), in Kairo one page for Appearance and
  Themes: the column lists Appearance alone (`Section::listed` lights it
  while Themes shows, and the header says Appearance), and both pages head
  a row of tabs, Appearance, Installed, Marketplace, Add from URL and
  Create (`appearance_tabs`), the last four being Themes' own.
  Appearance's tab: each theme as an outlined tile showing a small
  window in its own colours. Tiles are at least 150 px wide and grouped by
  family, with a separate group for custom themes. Each group is sorted by name, with
  Yap pinned first.
  Long names end in an ellipsis.
  All, Dark and Light filter the tiles
  and hide empty groups. A click shows and keeps the theme, and its preview
  gains a check. Its full name stays beside the filter, above a divider
  that stays visible on the raised card. New theme opens the
  editor on a copy of the theme shown (Start
  from takes another, and its name unless it was renamed); each custom
  theme's pencil edits it. A colour's swatch opens its `ColourPad` card and
  its field shows its change at once, or says "Not a colour"; Save keeps the
  theme among the person's own and chooses it, Cancel (or leaving Appearance
  or Settings) shows the theme from before, and a saved one's Delete asks
  once more. The Import menu accepts a theme from a file or the clipboard.
  The editor's Export and Copy share a theme through a file or the clipboard
  (see [themes](../themes.md#sharing-themes)). A line under the title says
  how it went. Then Kairo's Try it card (`live_preview.rs`): a small Kairo
  in the shown theme's colours, made-up servers, channels, two messages,
  the box to write in and two members, each part a button ringed under
  the pointer. A click (`Event::PreviewPick`, by the colour's token) opens
  the colour editor on a copy of the theme, as New theme does, with that
  colour's picker open under the editor's own live window. Then
  Font (`font.rs`): Choose font files opens the system's file dialog for TTF,
  OTF, TTC and WOFF files, which draw the whole window in
  their font; each file is listed with the faces it gave and a Remove, a file
  that isn't a font is left out with the reason under the list, and Reset to
  default goes back to DM Sans. The paths are kept as `ui_font_files` in
  `layout.json` and loaded at startup; the rows are measured again as the
  text size's change does. The Font smoothing list offers None, Grayscale
  (the default) and Subpixel. Changes take effect after restarting Yapfast.
  Subpixel samples each colour a third of a pixel apart in RGB order, for
  panels with red, green and blue stripes left to right. It works in
  software and on GPUs that support dual-source blending. Unsupported GPUs
  use Grayscale. Then Kairo's Custom images card (`custom_images.rs`,
  `kairo_images.rs`): Choose picture and Reset for the home button (the
  `logo` icon) and Read All, and Change any icon, a grid of every icon
  (`Icon::ALL`; the connections' can't be replaced) a click gives a
  picture of the person's own, ringed once changed, with Reset all. The
  pictures are kept as PNGs at most 256 px across in
  `<data>/kairo-images/`, named for what they replace, and drawn over any
  theme's icons in their own colours (the kit's `Icons::set_pictures`);
  the folder is the whole record. A picture being chosen opens in a frame
  first (`crop.rs`): drag to move it, zoom with the slider or wheel. The
  Text card's Draw text glow switch turns off the soft edge a theme puts
  round text, which is drawing rather than data: the shadow, the outline
  and the ink stay. Menus chooses whether a submenu opens beside its menu
  or folds down inside it. Sidebar and member list has the dock's list of
  who's in the call (off unless turned on; see
  [Who's in the call](../discord/voice.md#whos-in-the-call)) and Show
  activity cards, which keeps `activity_cards_hidden`, the pref the
  panel's eye writes. Off, the panel keeps its "Activity — N" heading and
  its eye, as Discord's does, and a click there shows the cards again.
  Turn on **Use plain folder icons** in the same card to replace the
  server previews in closed folders with a single icon in each folder's
  colour. This setting applies to the [server rail](navigation.md) on
  this device.
  **Colour badges by mention type** is on by default. Turn it off to
  show all server, folder and channel counts in the theme's red.
  The totals stay the same.
  Other people's profiles lists the profile switches, which the core is
  told of. The last, "Show connections on profile cards" (off by
  default), is the window's alone: the floating card lists the
  connections the profile already carries.
- Window (`pages/window.rs`): what the desktop sees of Yapfast. Icons
  (`desktop_icons.rs`): “Match the application icon to the theme” starts on
  for new users and anyone upgrading with the stock Yap icon. A saved custom
  image or preset stays active on upgrade, with matching off. When matching
  is on, the selected built-in theme supplies the icon. Themes without a
  matching icon use Yap. Turning matching off restores the manual choice
  and shows the built-in themes as preview tiles. Choosing Yap here keeps
  matching off.
  The tray uses the effective application icon by default. Turning off
  “Use the application icon in the tray” reveals the tray's own choices. A previously
  saved different preset or separate custom image starts with the switch
  off. The tray keeps its separate choice while the switch is on.
  The tile below the presets imports an image or selects the saved one.
  Point at a saved custom tile to show Replace. Imports accept PNG, ICO,
  JPEG or WebP files up to 8 MiB and 4096 × 4096 pixels.
  Yapfast keeps a 256 × 256 PNG copy in its data folder, preserving aspect
  ratio and adding transparent padding where needed.
  The running window and tray update as soon as a choice is made. On Linux,
  the window icon applies where the desktop uses X11 window icons. Desktops
  that use the application's desktop entry show the launcher icon there.
  The icon grids are made as the page shows and let go as it's left.
  Title bar: the system title bar's switch, where Yapfast can draw its
  own, and Discord's bar. Transparency: the see-through window (see
  [The window and the desktop](window.md)). Starting and closing:
  Discord's two startup switches on Windows and Linux outside the
  preview, Automatically open Yapfast when your computer starts up, and
  Start Yapfast minimized (to the tray), off until chosen and resting,
  shown off, while the first is off; Close to tray, saying where there's
  no tray; and Allow multiple windows.
- Discord: linking, as the sign-in screen's panel, while none is linked;
  then Unlink in a build with Matrix, hidden channels, reads marked on
  Discord, idle while away, blocked people's messages hidden, and those
  blocked, five more at a time, each with Unblock. Whether someone is
  using the computer (`away.rs`): a key, a click or the
  wheel in the window counts, and so does any input anywhere on the
  computer, as Discord's client reads it from the system (`system_idle`,
  `src/idle.rs`: Windows' last input time; on Wayland the compositor's
  idle notification, else GNOME's idle monitor; on X11 the screensaver
  extension); once nobody has for 15 s, Discord hears since when, with
  idle while away, and goes AFK and idle on its own clock, and moving
  pictures hold still until someone is back. A build that can't ask the
  system counts the window's input alone. Input in the window while someone
  is using it costs no message, only a time noted; one timer checks it
  against the system's, and while nobody is using it the system's is read
  every 10 s, as Discord's client reads it, to see who is back.
- Game Activity: sharing the game played (Discord keeps it), the games
  named by hand, added, edited and removed, and the programs never shown as
  a game, added, removed and switched off to allow one again
  (`blocked_games`), which detection takes at once,
  and a menu of the games detected now to choose one from
  (`Request::DetectedGamesMenu`, `MenuAct::BlockGame`). Save activity to Discord
  is off by default. It records the current account's opt-in on this device
  (`discord_activity_history`) separately from sharing the game or Spotify
  live. Reset stops new reports for this account and leaves earlier activity
  on Discord.
- Connected Apps, two cards. Connections: what they're for, the
  services to link and the accounts linked to the Discord account, a row
  each with its switches and its unlinking. Authorized apps: a search
  over the apps the account authorized, each a row opened to show what
  it may do and to deauthorize it; see
  [Connected Apps](../discord/people.md#connected-apps). The page keeps its
  search and the app opened (`AppsView`); the lists are the core's
  (`AppState::connected_apps`).
- About: the build with Copy version, the update switches, the releases
  (Updates in [the window](window.md#the-window-and-the-desktop)), with
  Kairo's Install updates automatically, which installs what a check finds
  and restarts (never during a call or with a message written and not
  sent); Kairo's Troubleshooting card, Copy log (the log's end under the
  build's summary, for a bug report) and Open log folder; Uninstall, for a
  copy the installer put there, which runs its uninstaller; Kairo's links
  and the icons' credits.

A setting that came with an update has a NEW tag after its name, and its
page's row in the list one too, until Settings leaves that page; what was
seen is kept in `layout.json` (`seen_new`), with the version a fresh
install has met (`first_version`). Which settings are tagged and when one
is new is the core's (`yapfast_core::new_tags`); `form::new_tag` draws
it.
