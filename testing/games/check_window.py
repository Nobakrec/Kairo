#!/usr/bin/env python3
"""Tries Kairo's game window on Windows, with the browser engine it really
uses: opens it with a page of its own as the game, and checks that messages
go both ways, that questions and notes show, that the window stays on its
page, and that closing it ends every process of it. Then it opens Wordle's
own page in it, with nobody signed in, to see that it loads in the window's
frame and greets it as Discord's client, and Gartic Phone's website.

    cargo build -p kairo-game-window --example window
    pip install playwright psutil
    python testing/games/check_window.py target/debug/examples/window.exe

Pictures of the window go in the folder --shots names.
"""

import argparse
import http.server
import json
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import psutil
from playwright.sync_api import sync_playwright

PAGE = "https://discord.com/kairo-game"
TOOLS = 9333
GAMES = {"Wordle": "1211781489931452447"}
SITE = "https://garticphone.com"

GAME = b"""<!doctype html><meta charset=utf-8><title>Game</title>
<body style="background:#1f6f54;color:#fff;font:16px sans-serif">The game <button id=press>Press</button>
<script>
window.got = [];
addEventListener('message', ({ data, origin }) => got.push([origin, data]));
parent.postMessage([0, { v: 1, encoding: 'json', client_id: '5' }], document.referrer || '*');
document.getElementById('press').onclick = () => parent.postMessage([1, { cmd: 'PRESSED' }], '*');
</script>"""

failures = []


def check(what, holds, shown=None):
    print(("ok    " if holds else "FAILED"), what, "" if shown is None else f"[{shown}]", flush=True)
    if not holds:
        failures.append(what)


class Window:
    """A window, and what it reports."""

    def __init__(self, program, job):
        # Chromium keeps a page on the internet from framing one on this
        # computer; only this test does that.
        arguments = f"--remote-debugging-port={TOOLS} --remote-allow-origins=* --disable-features=LocalNetworkAccessChecks,BlockInsecurePrivateNetworkRequests,PrivateNetworkAccessForNavigations"
        self.started = time.monotonic()
        self.process = subprocess.Popen(
            [program, "--game-window"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            env=dict(os.environ, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=arguments),
            encoding="utf-8",
        )
        self.reports = queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()
        self.tell(job)

    def read(self):
        for line in self.process.stdout:
            self.reports.put(json.loads(line))

    def tell(self, control):
        self.process.stdin.write(json.dumps(control) + "\n")
        self.process.stdin.flush()

    def heard(self, wanted, seconds=20):
        """The next report `wanted` takes, or None."""
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            try:
                report = self.reports.get(timeout=0.2)
            except queue.Empty:
                if self.process.poll() is not None:
                    return None
                continue
            if wanted(report):
                return report
        return None

    def processes(self):
        try:
            root = psutil.Process(self.process.pid)
            return [root, *root.children(recursive=True)]
        except psutil.Error:
            return []

    def memory(self):
        total = 0
        for process in self.processes():
            try:
                info = process.memory_info()
                total += getattr(info, "private", info.rss)
            except psutil.Error:
                pass
        return total / (1 << 20)

    def page(self, playwright, seconds=40, wanted=PAGE):
        """The window's page, through the engine's tools."""
        until = time.monotonic() + seconds
        while time.monotonic() < until and self.process.poll() is None:
            try:
                browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{TOOLS}")
                for context in browser.contexts:
                    for page in context.pages:
                        if page.url.startswith(wanted):
                            return page
                browser.close()
            except Exception:  # noqa: BLE001 - not there yet
                pass
            time.sleep(0.3)
        return None

    def ended(self, processes, seconds=15):
        """Whether the window and all it started are gone in time."""
        try:
            self.process.wait(seconds)
        except subprocess.TimeoutExpired:
            return False
        return not psutil.wait_procs(processes, seconds)[1]


def job(folder, address, origin, title="Test game", parameters=None, site=False):
    return {
        "title": title,
        "address": address,
        "origin": origin,
        "site": site,
        "parameters": parameters or {"frame_id": "f"},
        "dark": True,
        "links": False,
        "folder": str(folder),
    }


def own_page(playwright, program, folder, shots):
    class Site(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("content-type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(GAME)

        def log_message(self, *_):
            pass

    site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=site.serve_forever, daemon=True).start()
    origin = f"http://localhost:{site.server_port}"
    window = Window(program, job(folder, origin + "/?frame_id=f", origin))

    hello = window.heard(lambda report: "said" in report, 60)
    took = time.monotonic() - window.started
    check("the game loads and greets the window", hello and hello["said"][0] == 0, f"{took:.1f} s, {hello}")
    page = window.page(playwright)
    check("the window has its page at Discord's address", page is not None)
    if page is None:
        window.process.kill()
        return
    page.wait_for_timeout(500)
    check("its title is the game's", page.title() == "Test game", page.title())
    frame = next((frame for frame in page.frames if frame.url.startswith(origin)), None)
    check("the game is in a frame", frame is not None, [frame.url for frame in page.frames])
    check("nothing covers it", not page.is_visible("#cover"))
    check("it hears Discord's hello", frame.evaluate("got[0]")[0] == "https://discord.com", frame.evaluate("got"))
    check("it knows Discord's page has it", frame.evaluate("document.referrer") == "https://discord.com/")

    window.tell({"say": [1, {"cmd": "DISPATCH", "evt": "READY", "data": {"é": "✓"}}]})
    frame.wait_for_function("got.some(([, data]) => data[0] === 1)", timeout=5000)
    said = frame.evaluate("got.at(-1)[1]")
    check("Kairo's messages reach it", said == [1, {"cmd": "DISPATCH", "evt": "READY", "data": {"é": "✓"}}], said)
    frame.click("#press")
    check("a click in it reaches Kairo", window.heard(lambda report: report.get("said") == [1, {"cmd": "PRESSED"}], 5) is not None)

    window.tell({"ask": {"id": 7, "title": "Test game wants to", "lines": ["Know you", "Know more"], "yes": "Allow", "no": "Not now"}})
    page.wait_for_selector("#veil", state="visible", timeout=5000)
    check("a question's yes waits a moment", page.is_disabled("#yes"))
    page.wait_for_timeout(900)
    if shots:
        page.screenshot(path=str(shots / "question.png"))
    page.click("#yes")
    check("its answer reaches Kairo", window.heard(lambda report: report == {"answered": {"id": 7, "yes": True}}, 5) is not None)
    window.tell({"tell": "Games can't share links in Kairo yet"})
    page.wait_for_selector("#told", state="visible", timeout=5000)
    check("a note shows", page.inner_text("#told") == "Games can't share links in Kairo yet")

    for where, script in (
        ("the page", "location.href = 'https://example.com/'"),
        ("the page to the rest of Discord", "location.href = 'https://discord.com/app'"),
    ):
        page.evaluate(f"setTimeout(() => {{ {script} }})")
        page.wait_for_timeout(700)
        check(f"nothing takes {where} elsewhere", page.url == PAGE, page.url)
    frame.evaluate("setTimeout(() => { window.opened = window.open('https://example.com/') })")
    page.wait_for_timeout(700)
    check("the game opens no windows", len(page.context.pages) == 1 and not frame.evaluate("!!window.opened"), len(page.context.pages))
    denied = frame.evaluate("navigator.permissions.query({ name: 'microphone' }).then((it) => it.state)")
    check("the game has no microphone", denied == "denied", denied)

    before = window.memory()
    window.tell("front")
    page.wait_for_timeout(300)
    processes = window.processes()
    print(f"      {before:.0f} MB in {len(processes)} processes with a page this small", flush=True)
    window.tell("close")
    began = time.monotonic()
    check("closing it ends all of it", window.ended(processes), f"{time.monotonic() - began:.1f} s, exit {window.process.poll()}")

    # Kairo gone without a word: its end of the pipe closes.
    window = Window(program, job(folder, origin + "/", origin))
    window.heard(lambda report: "said" in report, 60)
    processes = window.processes()
    window.process.stdin.close()
    check("Kairo quitting closes it", window.ended(processes), window.process.poll())
    site.shutdown()
    site.server_close()

    # A game whose site is gone says so, and tries again when asked.
    window = Window(program, job(folder, origin + "/", origin))
    page = window.page(playwright)
    page.wait_for_selector("#again", state="visible", timeout=30000)
    check("one that doesn't load says so", "didn't load" in page.inner_text("#note"), page.inner_text("#note"))
    if shots:
        page.screenshot(path=str(shots / "failed.png"))
    processes = window.processes()
    window.tell("close")
    check("and closes", window.ended(processes))


def discords(playwright, program, folder, shots):
    """Discord's own pages, with nobody signed in: a game can't start, but
    its page loads in the frame and greets the client it finds above it."""
    for name, application in GAMES.items():
        origin = f"https://{application}.discordsays.com"
        query = "instance_id=i-1-pc-1&location_id=pc-1&launch_id=1&channel_id=1&frame_id=f&platform=desktop&discord_shim=1"
        window = Window(program, job(folder, f"{origin}/?{query}", origin, name))
        page = window.page(playwright)
        hello = window.heard(lambda report: "said" in report, 45)
        check(f"{name} loads and greets the window", hello is not None and hello["said"][0] == 0, hello)
        if page is not None:
            page.wait_for_timeout(4000)
            print("      frames:", [frame.url[:90] for frame in page.frames], flush=True)
            print("      note:", page.inner_text("#note") if page.is_visible("#cover") else "none", flush=True)
            if shots:
                page.screenshot(path=str(shots / f"{name.replace(' ', '-').lower()}.png"))
        print(f"      {window.memory():.0f} MB in {len(window.processes())} processes", flush=True)
        processes = window.processes()
        window.tell("close")
        check(f"{name}'s window closes", window.ended(processes))


def website(playwright, program, folder, shots):
    """A game's own website: it fills the window, which stays on it, and an
    address of its own copied there reaches Kairo."""
    window = Window(program, job(folder, SITE + "/", SITE, "Gartic Phone", site=True))
    page = window.page(playwright, wanted=SITE)
    check("Gartic Phone's website opens", page is not None)
    if page is None:
        window.process.kill()
        return
    page.wait_for_timeout(6000)
    print("      it's at", page.url, "and called", page.title(), flush=True)
    if shots:
        page.screenshot(path=str(shots / "website.png"))
    here = page.url
    page.evaluate("setTimeout(() => { location.href = 'https://example.com/' })")
    page.wait_for_timeout(1500)
    check("nothing takes it elsewhere", page.url == here, page.url)
    window.tell("front")
    page.wait_for_timeout(500)
    link = f"{SITE}/en/?c=0123456789"
    for text, wanted in ((link, link), ("https://example.com/", None)):
        copy = "(text) => { const area = document.createElement('textarea'); area.value = text; document.body.append(area); area.select(); document.execCommand('copy'); area.remove(); }"
        page.evaluate(copy, text)
        copied = window.heard(lambda report: "copied" in report, 3)
        check(f"copying {text} there " + ("reaches Kairo" if wanted else "doesn't"), (copied or {}).get("copied") == wanted, copied)
    print(f"      {window.memory():.0f} MB in {len(window.processes())} processes", flush=True)
    processes = window.processes()
    window.tell("close")
    check("its window closes", window.ended(processes))


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("program")
    options.add_argument("--shots", type=Path)
    options = options.parse_args()
    if options.shots:
        options.shots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, sync_playwright() as playwright:
        own_page(playwright, options.program, Path(folder), options.shots)
        discords(playwright, options.program, Path(folder), options.shots)
        website(playwright, options.program, Path(folder), options.shots)
    print(f"{len(failures)} failed" if failures else "all of it works")
    sys.exit(bool(failures))


main()
