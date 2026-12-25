# A game to test games with

`game.ts` is a page made with Discord's own Embedded App SDK that does what
Discord's games do and lists how each step went. The SDK reads every answer
against Discord's schema, so an answer in the wrong shape shows as a failed
step. `window.py` stands in for Kairo's game window where there's none: it
shows the window's page (`crates/kairo-game-window/src/page.html`) in headless
Chromium, with the test page as every game, and does what a test tells it. A
game on its own website, as Gartic Phone is, gets `site.html` in its place.

Once:

```sh
cd testing/games
bun install --frozen-lockfile && bun run build
pip install playwright && playwright install chromium
```

Then run Yapfast against [the fake Discord](../fake_discord.ts) with
`YAPFAST_GAME_WINDOW` naming `testing/games/window.py`, and start a game from
the + of the message bar. `window.py` says how to click in its window, pick
a picture for the game, read what the game found, take its picture, or cut it
off, over a local port:

```sh
printf 'click #yes\nresults\n' | nc -q 5 127.0.0.1 18440
```

`check_window.py` tries a game window by itself: on Windows the one Kairo
uses, as it says inside, and anywhere this stand-in, to try the check:

```sh
python testing/games/check_window.py testing/games/window.py
```

The fake's `/_control/game` has others start and join games; see
[`fake_games.ts`](../fake_games.ts). [Discord's games](../../docs/discord/games.md)
has how it all fits together.
