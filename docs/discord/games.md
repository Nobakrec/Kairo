# Discord's games

Kairo plays Discord's games, which Discord's API calls Activities: web pages
an app serves from `{application}.discordsays.com`, shown in a frame by
Discord's client, which they talk with. Kairo starts any game in Discord's
launcher and joins any that someone else started. Gartic Phone, which Discord
dropped in June 2025, it plays on [its own website](#gartic-phone).

Kairo has no browser engine in it, and doesn't get one: a game gets a window
of its own, in a process of its own, with the engine Windows already has
(WebView2). While nobody plays, none of it is loaded and Kairo's memory is
what it was. A game takes a few hundred MB while it's open, and gives all of
it back when its window closes. On Linux and macOS games have no window yet,
and Kairo offers none there.

## Kairo Games

Games are new and only Discord's own client is meant to show them, so they're
tried in a copy of Kairo first: Kairo Games, on the `kairo-games` branch. The
`games-copy` feature, in the branch's default features, makes it a program of
its own that runs beside Kairo and shares nothing with it:

| | Kairo | Kairo Games |
| --- | --- | --- |
| Data folder in `%LOCALAPPDATA%\yapfast` | `Yapfast\data` | `Kairo Games\data` |
| Saved logins | `io.github.yapfast.Yapfast` | `io.github.yapfast.KairoGames` |
| Starts with Windows as | Yapfast | Kairo Games |
| Updates itself, opens Discord links, answers Rich Presence | yes | no |

It asks to link an account again, and what it's signed in with, its settings
and its cache go with its data folder. `make-installer.ps1` sees the feature
and makes `Kairo-Games-{version}-windows-x64-setup.exe`, with an AppId of its
own; it doesn't belong in Kairo's releases. For Kairo itself to get games,
the branch is merged without `games-copy` among the default features.

## Using it

- The + of the message bar has Play a Game, in any channel or DM this
  account can write in. It lists every game Discord's launcher has, those
  played lately first (`recent_games` in `layout.json`), then Wordle and
  Gartic Phone. Its search finds any other game Discord has too, and Enter
  plays the first one found.
- A link to a Gartic Phone room, clicked in a chat, opens in the game's window.
- The game button in a call's dock lists the games going on in the call, to
  join, the first two of that list, and More Games. It's lit while one is
  going on.
- A line over the conversation says who plays a game in that channel or
  call, with Join, or Show and Leave for the one played here.
- The buttons of messages apps send work too: whatever makes Discord say
  this account plays a game here opens its window.

One game plays at a time, as in Discord's client; starting another closes the
first. Closing the window leaves the game.

## Which games there are

`GET /activities/shelf` is Discord's launcher: a config and an application for
each game. `games::shelf` keeps the name, one line of the description and the
icon's address of those that play on a computer and are out, in Discord's
`shelf_rank`, and leaves out those for adults unless Discord lets this account
see such. Play a Game asks for it when it opens, at most every 6 hours, as
Discord's client does. Until it comes, or if it doesn't, Wordle and Gartic
Phone still list.

Discord has several hundred more, in its App Directory. A search of two
letters or more looks there as well once the typing stops (`GET
/application-directory-static/search`), and what it finds lists after the
launcher's: by name, and then those on most servers first, since several go
by "Chess". `games::found` keeps the apps with an `embedded_activity_config`.
Asked for those alone (`exclude_non_embedded_apps`), Discord found nothing in
December 2026, and all of them say they're in development, so neither is gone
by. One under the name of a game in the launcher is somebody's copy of it, and
isn't listed.

The dialog (`yapfast-iced/src/game_picker.rs`) loads the icons of the rows in
view and lets go of them when it closes.

## Gartic Phone

Gartic Phone was one of Discord's games from March 2023 to June 2025. Discord
answers 404 for its app since, whoever asks, so nothing can start it there. It
goes on at garticphone.com, where one person makes a room and the others join
with its link, on Discord or not.

`games::site` names that website, and `games::Playing::visit` opens it in the
game's window, as a browser would, with nothing between it and Kairo. When the
person copies a link to their room there, with the site's own Invite button,
the window tells Kairo (`Report::Copied`), which offers to send it to the chat
the game was started from, like [anything a game shares](#sharing). The window
reads the clipboard only while it's in front, when something was just copied,
and says nothing of what isn't an address of that website.

The window stays on the website: a link elsewhere opens in the browser. Its
drawings may be downloaded, and nothing from anywhere else.

## How it starts

`Discord::play` (`yapfast-discord/src/service/games.rs`) starts a game with
its app's Entry Point command, as Discord's client does, so an app that posts
a message when it's started still does. The command comes from the app's own
index, `GET /applications/{application}/application-command-index`, which
Discord may take a few seconds to build (a 202), and answers with 404 once it
has the game no more.

An app may have to be added before Discord lets it start: when it answers the
command itself (`handler` 1) and neither this account nor the server has it,
as Discord's client asks, or when Discord refuses its index or its command.
`play` then fails with `games::NeedsApp`, and Kairo opens the authorization
that adds it to the account, the dialog authorization links open, with Add
and Play. Discord's own apps (`games::OWN`), Wordle among them, never have to
be added.

One going on in the channel is joined with `POST
/activities/{channel}/{application}`. That starts nothing: with no game going
on Discord answers 404, though docs.discord.food says it would start one.

The gateway then sends `EMBEDDED_ACTIVITY_UPDATE_V2`, which
`Tracker::game_changed` keeps in the snapshot's `games` and passes on as
`Live::Game`. When this account is among its players *in this session*, the
chat backend (`yapfast-core/src/discord_text.rs`, `game_changed`) starts
`games::Playing`, however the game was started. Dropping `Playing` closes the
window and tells Discord the account left.

## The window

`crates/kairo-game-window` is the window: `yapfast --game-window`, which
`main.rs` starts before anything else of Kairo's. It knows nothing of Discord.
Kairo writes it a `Job` as a line of JSON and `Control`s after it, and reads
its `Report`s; Kairo quitting ends its input, which closes it, and a window
that doesn't close within 3 seconds is ended.

A game's page only talks with a parent on Discord's own site, and may refuse
to be framed by another. So the window loads its own page (`page.html`, from
the program) at `https://discord.com/kairo-game`, answering that address
itself, with the game in a frame. Nothing is fetched from discord.com, and
everything else on it answers 404 in that window. The page carries messages
both ways and shows Kairo's questions over the game; a question's Yes unlocks
after 0.7 seconds, so a click meant for the game can't answer it.

The window is no browser: links, pop-ups, downloads, the microphone, the
camera and every other permission but sound are off, and it can't leave its
page. A game asks Kairo to open a link, and Kairo asks the person. Watch
Together and three others open links themselves, as in Discord's client
(`Application::links`): those the person clicks are asked about too.
The engine's tracking prevention is off, as Discord's client has none: a game
may wait for its ad.

The engine keeps the games' cookies and files in `games` in Kairo's data
folder, with up to 100 MB of cache.

## The talk with a game

`yapfast-discord/src/games/bridge.rs` answers what Discord's
[Embedded App SDK](https://github.com/discord/embedded-app-sdk) sends:
messages are `[opcode, payload]`, a payload being a command with a nonce its
answer repeats. The game's page is somebody else's program, so:

- This account's login never leaves Kairo's own process. The window and the
  page get a proxy ticket, which only says who plays.
- A game asks for scopes with `AUTHORIZE`; Kairo shows what they mean and
  gets a code from Discord only once the person allows it. A game allowed the
  same before, that asks not to bother them, isn't asked about again.
- Only after `AUTHENTICATE` with the token its server got for the code, which
  Discord confirms is for this game and this account, does the page get what
  those scopes cover. Until then every such command fails with code 4006.

| Works | Answers that it can't |
| --- | --- |
| Who plays and their nicknames, live | Purchases |
| The channel, this account's permissions and profile in the server | Changing voice settings |
| Who is in the voice channel and who talks | Quests |
| Friends, what was bought, the language | Picture in picture |
| Opening links, `/.proxy` tickets | |
| Sharing a link or a picture, inviting people, uploading a picture | |

A command Kairo doesn't know fails with 4002, as in Discord's client, which
games expect of older clients. The log says once what each game was refused.

## Sharing

A game's Share and Invite buttons (`SHARE_LINK`, `OPEN_SHARE_MOMENT_DIALOG`,
`OPEN_INVITE_DIALOG`) give the person a `games::Share`: Kairo's window comes
forward with the dialog that forwards messages, which goes to up to five
chats, with the one the game is played in chosen, except for an invite. The
game is told how it went and its window comes back.

- A link is `https://discord.com/activities/{application}` with who shared it
  and what the game added, after the game's own words. An `@everyone` in
  those calls nobody.
- A picture has to be on Discord's CDN. Its link there runs out, so it's
  downloaded and sent as a file.
- An invite is one to the channel with the game as its `target_application`.
  Only servers have them.

`INITIATE_IMAGE_UPLOAD` opens Windows' own dialog over the game to pick a
PNG, JPEG or GIF, which goes to `POST /applications/{application}/attachment`.

## Testing

`testing/fake_games.ts` is Discord's side in the fake server, and the
`games` tests of `yapfast-discord/tests/fake_server` start, join and leave
games and play the page's part of the talk.

`testing/games/` plays a game for real, short of the window on Windows: a
page made with Discord's own SDK, which checks every answer against Discord's
schema, in a stand-in for the window made with Chromium. Its
[README](../../testing/games/README.md) says how to run it.

`testing/games/check_window.py` tries the window itself on Windows, with
WebView2, and opens Wordle's own page in it with nobody signed in, and Gartic
Phone's website.

`YAPFAST_GAME_DEVTOOLS=1` opens the engine's tools beside a game on Windows.
`YAPFAST_LOG=yapfast::game,yapfast_discord::games` logs what a game writes to
its console, whatever that is, and what it was refused. Without it the log
has when a game's window opened and ended, how many messages went each way
and the processor time the window took, why Discord refused to start one, and
what each game asked for that it didn't get.

Wordle has been played on Discord itself, on Windows 10: Kairo Games took
52 MB with the game open, and the same once it was closed.
