# Discord's games

Kairo plays Discord's games, which Discord's API calls Activities: web pages
an app serves from `{application}.discordsays.com`, shown in a frame by
Discord's client, which they talk with. Wordle and Gartic Phone can be started
from Kairo; any game someone else started can be joined.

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

- The + of the message bar has Play a Game, with Wordle and Gartic Phone,
  in any channel or DM this account can write in.
- The game button in a call's dock lists the games going on in the call, to
  join, and the two to start. It's lit while one is going on.
- A line over the conversation says who plays a game in that channel or
  call, with Join, or Show and Leave for the one played here.
- The buttons of messages apps send work too: whatever makes Discord say
  this account plays a game here opens its window.

One game plays at a time, as in Discord's client; starting another closes the
first. Closing the window leaves the game.

## How it starts

`Discord::play` (`yapfast-discord/src/service/games.rs`) looks for the app's
Entry Point command in its command index and uses it, as Discord's client
does, so an app that posts a message when it's started still does. Without
one it asks `POST /activities/{channel}/{application}`, which also joins a
game going on. The gateway then sends `EMBEDDED_ACTIVITY_UPDATE_V2`, which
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
camera and every other permission are off, and it can't leave its page. A
game asks Kairo to open a link, and Kairo asks the person.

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
| Who plays and their nicknames, live | Inviting people, sharing a link or a picture |
| The channel, this account's permissions and profile in the server | Purchases |
| Who is in the voice channel and who talks | Changing voice settings |
| Friends, what was bought, the language | Quests |
| Opening links, `/.proxy` tickets | Picture in picture |

A command Kairo doesn't know fails with 4002, as in Discord's client, which
games expect of older clients.

## Testing

`testing/fake_games.ts` is Discord's side in the fake server, and the
`games` tests of `yapfast-discord/tests/fake_server` start, join and leave
games and play the page's part of the talk.

`testing/games/` plays a game for real, short of the window on Windows: a
page made with Discord's own SDK, which checks every answer against Discord's
schema, in a stand-in for the window made with Chromium. Its
[README](../../testing/games/README.md) says how to run it.

`testing/games/check_window.py` tries the window itself on Windows, with
WebView2, and opens Wordle's and Gartic Phone's own pages in it with nobody
signed in. GitHub runs it on the `kairo-games` branch when the window
changes (`.github/workflows/games.yml`).

`YAPFAST_GAME_DEVTOOLS=1` opens the engine's tools beside a game on Windows.
`YAPFAST_LOG=yapfast::game,yapfast_discord::games` logs what a game writes to
its console, whatever that is, and what it was refused.

## Still to check

On real Discord: how Wordle and Gartic Phone take what's in the right column
above, and what the engine makes of them on Windows.
