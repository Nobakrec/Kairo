#!/usr/bin/env python3
"""Stands in for Kairo's game window where there's none: a headless Chromium,
through Playwright, that shows crates/kairo-game-window/src/page.html with the
test game (game.html) in its frame, as the window on Windows does with
WebView2. A game on its own website gets site.html, and what's copied there
goes to Kairo. YAPFAST_GAME_WINDOW names it to Kairo; see README.md.

A test tells it what to do as the person would, a line at a time on
127.0.0.1:$KAIRO_GAME_PORT (18440), and gets a line of JSON back:
  click SELECTOR       a click in the window's own page, or the website
  game SELECTOR        a click in the game
  type TEXT            keys, wherever the focus is
  pick [FILE]          the picture picked for a game that wants one, or none
  results              what the game found (its `window.results`)
  run SCRIPT           what a line of JavaScript gives in the game
  text SELECTOR        what the window's own page says there, or the website
  requests             every address asked for
  shot FILE            a picture of the window
  reload               the window loads the game again (one that reloads
                       itself loses Discord's client too: its page then
                       says it came from itself, and the SDK writes there)
  offline / online     the game's site stops and starts answering
  close                the person closes the window
"""

import asyncio
import json
import os
import sys
from pathlib import Path

from playwright.async_api import Error, async_playwright

HERE = Path(__file__).resolve().parent
WINDOW = HERE.parent.parent / "crates/kairo-game-window/src"
PAGE = "https://discord.com/kairo-game"

SHIM = """
if (window === window.top) {
  const listeners = [];
  window.chrome = window.chrome ?? {};
  window.chrome.webview = {
    postMessage: (message) => window.kairoHeard(message),
    addEventListener: (kind, listener) => { if (kind === 'message') listeners.push(listener); },
  };
  window.kairoGives = (data) => { for (const listener of listeners) listener({ data }); };
}
"""


# What's copied on a game's own website, as Windows tells the window of it.
COPIES = "if (window === window.top) navigator.clipboard.writeText = (text) => window.kairoCopied(text);"


def tell(line: str) -> None:
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


async def main() -> None:
    loop = asyncio.get_running_loop()
    controls = asyncio.StreamReader(limit=4 << 20)
    await loop.connect_read_pipe(lambda: asyncio.StreamReaderProtocol(controls), sys.stdin)
    job = json.loads(await controls.readline())
    closed = asyncio.Event()
    requests: list[str] = []
    online = True

    async with async_playwright() as playwright:
        # check_window.py, which tries the window itself, tries this one too.
        arguments = os.environ.get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "").split()
        browser = await playwright.chromium.launch(args=arguments)
        context = await browser.new_context(viewport={"width": 1200, "height": 780})
        page = await context.new_page()
        policy = (WINDOW / "lib.rs").read_text().split('"default-src', 1)[1].split('"', 1)[0]
        policy = ("default-src" + policy).replace("{origin}", job["origin"])

        async def answer(route):
            request = route.request
            requests.append(request.url)
            if request.url == PAGE:
                await route.fulfill(
                    body=(WINDOW / "page.html").read_text(),
                    headers={
                        "content-type": "text/html; charset=utf-8",
                        "content-security-policy": policy,
                        "referrer-policy": "origin",
                    },
                )
                return
            if request.is_navigation_request():
                try:
                    top = request.frame == page.main_frame
                except Error:
                    # A link the page opens itself, whose window isn't there
                    # yet, goes to Kairo instead.
                    tell(json.dumps({"link": request.url}))
                    await route.abort()
                    return
            else:
                top = False
            if top:
                if job["site"] and request.url.startswith(job["origin"] + "/"):
                    await route.fulfill(body=(HERE / "site.html").read_text(), headers={"content-type": "text/html; charset=utf-8"})
                    return
                # The window stays on its page: this answer changes nothing.
                if job["site"]:
                    tell(json.dumps({"link": request.url}))
                await route.fulfill(status=204)
                return
            if request.url.startswith("http://localhost:"):
                await route.continue_()
                return
            if not online or not request.url.startswith(job["origin"] + "/"):
                await route.abort("internetdisconnected")
                return
            path = request.url.removeprefix(job["origin"]).split("?")[0]
            name, kind = {"/": ("game.html", "text/html"), "/game.js": ("game.js", "text/javascript")}.get(path, (None, None))
            if not name:
                await route.fulfill(status=404, body="")
                return
            await route.fulfill(
                body=(HERE / name).read_text(),
                # Discord's own clients only may show a game.
                headers={
                    "content-type": f"{kind}; charset=utf-8",
                    "content-security-policy": "frame-ancestors 'self' https://discord.com https://ptb.discord.com https://canary.discord.com",
                },
            )

        await context.route("**/*", answer)
        await page.add_init_script(COPIES if job["site"] else SHIM)

        async def give(message) -> None:
            await page.evaluate("(data) => window.kairoGives(data)", message)

        async def heard(_source, line) -> None:
            if line == "ready":
                await give({"open": {key: job[key] for key in ("title", "address", "origin", "parameters", "dark", "links")}})
            else:
                tell(line)

        await page.expose_binding("kairoHeard", heard)
        await page.expose_binding("kairoCopied", lambda _source, text: tell(json.dumps({"copied": text})))

        # The window says so when the game's own page doesn't load.
        def failed(request) -> None:
            if request.url == job["address"]:
                asyncio.ensure_future(give({"failed": "The game didn't load. Check your connection."}))

        page.on("requestfailed", failed)

        page.on("popup", lambda popup: asyncio.ensure_future(popup.close()))
        await page.goto(job["address"] if job["site"] else PAGE)

        async def obey() -> None:
            while line := await controls.readline():
                control = json.loads(line)
                if control == "close":
                    break
                # The person's picture comes with a test's `pick`.
                if control not in ("front", "pick"):
                    await give(control)
            closed.set()

        async def person(reader, writer) -> None:
            nonlocal online
            while line := (await reader.readline()).decode().rstrip("\n"):
                verb, _, rest = line.partition(" ")
                game = page.frames[1] if len(page.frames) > 1 else None
                try:
                    value = True
                    if verb == "click":
                        await page.click(rest, timeout=5000)
                    elif verb == "game":
                        await game.click(rest, timeout=5000)
                    elif verb == "type":
                        await page.keyboard.type(rest)
                    elif verb == "pick":
                        tell(json.dumps({"picked": rest or None}))
                    elif verb == "results":
                        value = await game.evaluate("window.results")
                    elif verb == "run":
                        value = await game.evaluate(rest)
                    elif verb == "text":
                        value = await page.inner_text(rest, timeout=5000) if await page.is_visible(rest) else None
                    elif verb == "requests":
                        value = requests
                    elif verb == "shot":
                        await page.screenshot(path=rest)
                    elif verb == "reload":
                        await page.evaluate("game.src = game.src")
                    elif verb in ("offline", "online"):
                        online = verb == "online"
                    elif verb == "close":
                        closed.set()
                    else:
                        value = {"unknown": verb}
                except Exception as error:  # noqa: BLE001 - told to the test
                    value = {"error": str(error).splitlines()[0]}
                writer.write(json.dumps(value).encode() + b"\n")
                await writer.drain()

        obeying = asyncio.ensure_future(obey())
        port = int(os.environ.get("KAIRO_GAME_PORT", "18440"))
        server = await asyncio.start_server(person, "127.0.0.1", port)
        await closed.wait()
        server.close()
        obeying.cancel()
        await browser.close()


asyncio.run(main())
