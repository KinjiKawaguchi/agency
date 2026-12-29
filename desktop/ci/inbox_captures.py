"""Capture the production inbox list against a disposable node serving the public fixtures, inside the CI X display."""
import http.server
import json
import os
import pathlib
import shutil
import socket
import subprocess
import threading
import time
import tomllib

assert os.environ.get("CI") == "true", "Native captures run in hosted CI only"
ROOT = pathlib.Path(__file__).resolve().parents[1]
FIXTURES = ROOT.parent / "testdata" / "client"
OUTPUT = ROOT / "artifacts"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
BINARY = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "agency-desktop"
IDENTITY = (f"linux/{VERSION}", "1")


def fixture(name):
    return json.loads((FIXTURES / name).read_text())


def me(state):
    """The viewer, with changes held for the root key unless the inbox is to be empty. In `partial` the viewer is
    also in team `web`, whose read fails."""
    body = fixture("me.json")
    body["rootChanges"] = [] if state == "empty" else fixture("me-root-changes.json")["rootChanges"]
    if state == "partial":
        body["orgs"][0]["teams"].append({"id": "web", "label": "Web"})
    return body


def long_thread():
    """Eight posts after the first explanation, so that the older ones fold: one is the owner's, one chose."""
    posts = [{"from": "backend" if index % 2 else "frontend", "at": f"2026-01-0{2 + index // 4}T0{index}:00:00Z",
              "text": f"Note {index + 1} on the key: what was checked, and what is left to check before it is made."}
             for index in range(8)]
    posts[6]["by"], posts[6]["from"], posts[6]["text"] = "alice", "owner", "Make it after the review."
    posts[7]["choice"] = "make"
    return posts


def explanation():
    """An explanation with a page and every kind of part the app draws, in fictional words."""
    return {
        "summary": "Make the release key now, or after the build review?",
        "page": {"html": "<!doctype html><p>Chart</p>",
                 "fallback": "A chart of the two ways: the build waits 0 days if the key is made now, 2 after the review."},
        "background": {
            "about": "The key that signs the desktop builds, as https://example.com/release-key says.",
            "whyNow": "The next build is due on Friday.",
            "ifNobodyDecides": "The build waits for the key.",
            "terms": [{"term": "Release key", "meaning": "The key that signs the builds people install."}],
        },
        "parts": [
            {"type": "delta", "title": "If made now",
             "rows": [{"label": "Build wait", "from": "2 days", "to": "0 days", "effect": "better"},
                      {"label": "Review time", "from": "3 days", "to": "1 day", "effect": "worse"}]},
            {"type": "bars", "title": "Review done", "unit": "%", "max": 100,
             "items": [{"label": "Linux", "value": 80}, {"label": "Windows", "value": 45}]},
            {"type": "table", "title": "The two ways", "columns": ["", "Now", "After the review"],
             "rows": [["Ready on", "Friday", "Monday"], ["Risk", "Higher", "Lower"]], "recommended": 2},
            {"type": "checklist", "title": "Before making it",
             "items": [{"text": "Release machine ready", "done": True}, {"text": "Review signed off"}]},
            {"type": "caution", "text": "A key cannot be changed once builds are signed with it."},
            {"type": "mock", "title": "Release page", "html": "<p>Release</p>",
             "fallback": "The release page with the new signature line."},
            {"type": "source", "text": "The build plan of the app team, https://example.com/build-plan"},
        ],
    }


# The states whose node holds a decision for each request: one on its way, one the team refused.
LOGGED = {
    "sending": {"kind": "queued", "attempts": 1, "nextAt": "2026-01-02T00:05:00Z"},
    "teamrefused": {"kind": "refused", "message": "The request is no longer waiting."},
}


def decisions(state):
    """The node's decision log: empty, but for the states of `LOGGED`."""
    if state not in LOGGED:
        return {"entries": []}
    view = team(state)["view"]
    # Words with no option picked are a comment on a request that has options, so a decision on one says which it picked.
    return {"entries": [{"id": f"d-{request['id']}", "org": view["org"], "team": view["team"], **request["answerWith"],
                         **({"choice": request["options"][0]["key"]} if request.get("options") else {}),
                         "text": "Make it now", "decidedAt": "2026-01-02T00:00:00Z", "state": LOGGED[state]}
                        for request in view["requests"]]}


def team(state):
    body = fixture("team-snapshot-local.json")
    body["mine"] = [] if state in ("empty", "change") else ["r-1", "r-2"]
    request = body["view"]["requests"][0]
    if state == "explanation":
        request["context"] = "Make the release key now, or after the build review?"
        request["explanation"] = explanation()
        request["thread"] = []
    elif state in ("item", "box", "confirm", "declined", "held", "rewritten", *LOGGED):
        request["context"] = "The signing key for the release is due. Make it now, or after the review of the build?"
        request["options"] = [{"key": "make", "text": "Make it now", "isRecommended": True},
                              {"key": "wait", "text": "After the review", "isRecommended": False}]
        request["blocks"] = ["backend"]
        request["document"] = "# Release key\n\nThe key signs the desktop builds. It is kept on the release machine."
        request["thread"] = long_thread()
        if state == "rewritten":
            request["context"] = "The signing key for the release is due. Make it now, or wait for the new build plan?"
            # A rewritten explanation is another explanation: the box the person began holds until they read it.
            request["explanation"] = explanation()
    else:
        request["thread"] = [
            {"from": "lead", "text": "The key is ready to make once you agree.", "at": "2026-01-02T00:00:00Z"}]
    return body


class Node(http.server.BaseHTTPRequestHandler):
    state = "ready"
    calls = []
    posts = []

    def log_message(self, *_):
        pass

    def do_POST(self):
        """A decision the app signs with its throwaway key: the key is no device of the account, so it is refused."""
        length = int(self.headers.get("content-length", "0"))
        self.rfile.read(length)
        self.posts.append(self.path)
        data = json.dumps({"error": "The key is not a device of this account."}).encode()
        code = 403 if self.path == "/api/orgs/acme/teams/app/envelopes" else 404
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.calls.append((self.path, self.headers.get("x-agency-client"),
                           self.headers.get("x-agency-client-api")))
        state = self.state
        code, body = 200, None
        if self.path == "/api/about":
            body = {"capabilities": ["richRequests"], "contracts": {"clientApi": {"oldest": 1, "current": 1}}}
        elif state == "loading":
            time.sleep(30)
        elif state == "refused":
            code = 403
        elif state == "other":
            code = 503
        elif self.path == "/api/me":
            body = me(state)
        elif self.path == "/api/decisions?limit=200":
            body = decisions(state)
        elif self.path == "/api/orgs/acme/teams/app/view":
            body = team(state)
        elif self.path == "/api/orgs/acme/teams/web/view" and state == "partial":
            code = 503
        else:
            code = 404
        data = json.dumps(body if body is not None else {"error": "fixture"}).encode()
        try:
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass


def free_ports():
    for port in range(4700, 4800):
        with socket.socket() as probe:
            try:
                probe.bind(("127.0.0.1", port))
            except OSError:
                continue
        yield port


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def window_for(app):
    for _ in range(100):
        assert app.poll() is None, "the app exited before drawing"
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(app.pid),
                                "--name", "Agency"], capture_output=True, text=True)
        if found.returncode == 0 and found.stdout.strip():
            return found.stdout.splitlines()[0]
        time.sleep(0.1)
    raise AssertionError("the app window did not appear")


def is_painted(window, path):
    """Save the window and say whether it shows more than one colour (see startup_captures.py)."""
    for _ in range(10):
        command("import", "-window", window, str(path))
        if int(command("identify", "-format", "%k", str(path))) > 1:
            return True
        time.sleep(0.5)
    return False


def first_frame(window, path):
    """Whether the window shows its first frame within 20 s, before anything is sent to it. The window is sized only
    after that: a size changed while the first frame is drawn can drop it (the renderer finds its surface out of date
    and shows nothing), and nothing draws again until an event comes. On slower runners every Japanese start, whose
    first frame takes longest, stayed one colour that way."""
    for _ in range(40):
        command("import", "-window", window, str(path))
        if int(command("identify", "-format", "%k", str(path))) > 1:
            return True
        time.sleep(0.5)
    return False


DROPPED = "surface is out of date"


def say_dropped(name, log):
    """Name a start whose renderer dropped a frame, from the GPUI log the development run writes."""
    log.flush()
    if DROPPED in pathlib.Path(log.name).read_text(errors="replace"):
        print(f"{name}: the renderer dropped a frame ({DROPPED})", flush=True)


def threads(pid):
    """Each thread's name, state and CPU ticks, from /proc."""
    found = []
    for task in sorted(pathlib.Path(f"/proc/{pid}/task").iterdir()):
        stat = (task / "stat").read_text()
        name = stat[stat.index("(") + 1:stat.rindex(")")]
        fields = stat[stat.rindex(")") + 2:].split()
        found.append(f"{task.name} {name} {fields[0]} utime={fields[11]}")
    return found


def describe_stall(app, window, log):
    """Write what a start that never drew is doing: the windows over it, its threads twice, a second apart, and
    their stacks."""
    if not shutil.which("xwininfo"):
        subprocess.run(["sudo", "-n", "apt-get", "install", "-y", "-qq", "x11-utils"], stdout=log, stderr=log)
    for arguments in (["-id", window, "-stats"], ["-root", "-tree"]):
        found = subprocess.run(["xwininfo", *arguments], capture_output=True, text=True)
        log.write(found.stdout + found.stderr)
    log.write("threads:\n" + "\n".join(threads(app.pid)) + "\n")
    time.sleep(1)
    log.write("a second later:\n" + "\n".join(threads(app.pid)) + "\n")
    if not shutil.which("gdb"):
        subprocess.run(["sudo", "-n", "apt-get", "install", "-y", "-qq", "gdb"], stdout=log, stderr=log)
    stacks = subprocess.run(["sudo", "-n", "gdb", "-p", str(app.pid), "-batch", "-ex", "thread apply all bt 40"],
                            capture_output=True, text=True, timeout=120)
    log.write(stacks.stdout + stacks.stderr)
    log.flush()


def launch_and_save(arguments, width, name, log, before_save):
    """Start the app with `arguments` and save its window at `width`. Says whether it drew."""
    app = subprocess.Popen([str(BINARY), *arguments], stdout=log, stderr=subprocess.STDOUT)
    try:
        window = window_for(app)
        if not first_frame(window, OUTPUT / f"{name}.png"):
            say_dropped(name, log)
            describe_stall(app, window, log)
            return False
        command("xdotool", "windowfocus", "--sync", window)
        command("xdotool", "mousemove", "--window", window, "20", "20")
        # The window opens centred on the display, so a wider one would run off its right edge and the capture would
        # cut it there: it goes to the corner first.
        command("xdotool", "windowmove", "--sync", window, "0", "0")
        # The window opens at 1000 x 720, so this is always one change of size, never two in a row.
        command("xdotool", "windowsize", "--sync", window, str(width), "820")
        time.sleep(2)
        before_save(window)
        painted = is_painted(window, OUTPUT / f"{name}.png")
        say_dropped(name, log)
        if not painted:
            describe_stall(app, window, log)
            # An idle window draws again on an event: raise it and click the heading's text, which does nothing.
            command("xdotool", "windowraise", window)
            command("xdotool", "mousemove", "--window", window, "20", "20", "click", "1")
            time.sleep(2)
            painted = is_painted(window, OUTPUT / f"{name}.png")
            if painted:
                print(f"{name}: drew only after it was raised and clicked", flush=True)
                log.write("drew only after it was raised and clicked\n")
        return painted
    finally:
        app.terminate()
        app.wait(timeout=10)


def capture(address, state, locale, theme, width, before_save=lambda _: None, extra=(), label=None):
    """Capture one state of the inbox that the node at `address` answers for."""
    Node.state = state
    arguments = ["--development-node", address, "--language", locale, "--appearance", theme,
                 "--development-account", "alice", *extra]
    return capture_start(arguments, width, f"inbox-{label or state}-{locale}-{theme}-{width}", before_save)


def capture_start(arguments, width, name, before_save=lambda _: None):
    """Capture one start as `name`; one whose window never draws is described in its log and started again, at most
    three times. Says whether it was captured, so that every one is tried before the run fails."""
    with (OUTPUT / f"{name}.log").open("w") as log:
        for attempt in range(1, 4):
            if launch_and_save(arguments, width, name, log, before_save):
                break
            print(f"{name}: start {attempt} showed one colour for 5 s", flush=True)
        else:
            print(f"{name}.png stayed one colour in three starts: the app did not draw (see {name}.log)", flush=True)
            return False
    print(f"Captured {name}", flush=True)
    return True


# Where the heading's two buttons are in the real window, as the captures show them: their centres, in pixels from the
# window's top left, by language and by the width's band (below 720 px the list is the page, from 1400 px it is 20 px wider
# than between). The title of the Japanese heading is wider, so from 720 px its buttons wrap to a row of their own.
BUTTONS = {
    ("en", 390): {"reread": (237, 35), "settings": (331, 35)},
    ("en", 1000): {"reread": (186, 35), "settings": (280, 35)},
    ("en", 1560): {"reread": (206, 35), "settings": (300, 35)},
    ("ja", 390): {"reread": (250, 36), "settings": (347, 36)},
    ("ja", 1000): {"reread": (85, 76), "settings": (181, 76)},
    ("ja", 1560): {"reread": (85, 76), "settings": (181, 76)},
}


def press_button(window, locale, width, button):
    """Press the heading's "Read again" or "Settings"."""
    band = 390 if width < 720 else 1000 if width < 1400 else 1560
    x, y = BUTTONS[(locale, band)][button]
    command("xdotool", "mousemove", "--window", window, str(x), str(y), "click", "1")
    time.sleep(3)


def press_read_again(window, locale, width):
    press_button(window, locale, width, "reread")


def read_again_after_failing(locale):
    """Fail the next read, then press the heading's "Read again" of the 1000 px window."""
    def run(window):
        Node.state = "other"
        press_read_again(window, locale, 1000)
    return run


def open_settings(locale, width):
    """Press the heading's "Settings": the sheet of the setting opens over the list."""
    def run(window):
        press_button(window, locale, width, "settings")
    return run


def open_first_row(width):
    """Open the first row of the list: 340 px wide (360 from 1400 px) from the left edge of a column of at most 1200 px (1760 from 1400 px), clicked on its
    title, 230 px down, under the first group's heading; the row ends above 280 px, so a click lower opens the next
    one. The pointer rests on the row first, so that the window has drawn the rows (an
    idle one draws on the move) before the click."""
    def click(window):
        page = 1760 if width >= 1400 else 1200
        left = (width - min(width, page)) // 2 if width >= 720 else 0
        command("xdotool", "mousemove", "--window", window, str(left + 150), "230")
        time.sleep(2)
        command("xdotool", "click", "1")
        time.sleep(2)
    return click


def step_with_keys(window):
    """Press j twice: the first step opens the first request, the second the next one. The keys go through the X
    test extension to the focused window, as a keyboard's do."""
    command("xdotool", "key", "--delay", "300", "j", "j")
    time.sleep(2)


SIGNER = ("--development-signer",)


def pick_first_option(window):
    """Open the first row, then press 1: the first option is picked in the box."""
    command("xdotool", "key", "--delay", "300", "1")
    time.sleep(2)


def open_then(width, *keys):
    """Open the first row as `open_first_row` does, then press each key in turn, as a keyboard does."""
    opening = open_first_row(width)

    def run(window):
        opening(window)
        for key in keys:
            command("xdotool", "key", "--delay", "300", key)
            time.sleep(2)
    return run


def hold_the_box(width, locale):
    """Open the first row, pick an option, then read again after the node rewrote the explanation: the box is held.
    Only from 720 px: below it the item takes the list's place, so "Read again" is out of reach while a request is open,
    and a request opened again shows the explanation as it is, so no held box is drawn there."""
    assert width >= 720, width
    opening = open_first_row(width)

    def run(window):
        opening(window)
        command("xdotool", "key", "--delay", "300", "1")
        time.sleep(2)
        Node.state = "rewritten"
        press_read_again(window, locale, width)
    return run


def main():
    ports = free_ports()
    node = http.server.ThreadingHTTPServer(("127.0.0.1", next(ports)), Node)
    closed = f"http://127.0.0.1:{next(ports)}"
    address = f"http://127.0.0.1:{node.server_port}"
    thread = threading.Thread(target=node.serve_forever, daemon=True)
    thread.start()
    captured = []
    try:
        for locale in ["en", "ja"]:
            for state in ["ready", "partial"]:
                for theme in ["light", "dark"]:
                    for width in [390, 1000, 1560]:
                        captured.append(capture(address, state, locale, theme, width))
            for state in ["loading", "empty", "refused", "other"]:
                captured.append(capture(address, state, locale, "light", 1000))
            captured.append(capture(closed, "unreachable", locale, "light", 1000))
            captured.append(capture(address, "kept", locale, "light", 1000, read_again_after_failing(locale)))
            for theme in ["light", "dark"]:
                for width in [390, 1000, 1560]:
                    captured.append(capture(address, "item", locale, theme, width, open_first_row(width)))
                    captured.append(capture(address, "keys", locale, theme, width, step_with_keys))
                    captured.append(capture(address, "explanation", locale, theme, width, open_first_row(width)))
            captured.append(capture(address, "change", locale, "light", 1000, open_first_row(1000)))
            for theme in ["light", "dark"]:
                for width in [390, 1000, 1560]:
                    captured.append(capture(address, "box", locale, theme, width, open_then(width, "1"), SIGNER))
                    captured.append(capture(address, "confirm", locale, theme, width,
                                            open_then(width, "1", "ctrl+Return"), SIGNER))
                    captured.append(capture(address, "declined", locale, theme, width,
                                            open_then(width, "1", "ctrl+Return", "Return"), SIGNER))
                    for state in LOGGED:
                        captured.append(capture(address, state, locale, theme, width, open_first_row(width), SIGNER))
                # The column layout starts at 1400 px; the box beside the posts is captured at that width as well.
                captured.append(capture(address, "box", locale, theme, 1400, open_then(1400, "1"), SIGNER))
                for width in [1000, 1560]:
                    captured.append(capture(address, "held", locale, theme, width, hold_the_box(width, locale), SIGNER))
                for width in [390, 1000, 1560]:
                    captured.append(capture(address, "ready", locale, theme, width, open_settings(locale, width),
                                            label="settings"))
    finally:
        node.shutdown()
        node.server_close()
        thread.join()
    identities = {(client, api) for _, client, api in Node.calls}
    assert identities == {IDENTITY}, identities
    print(f"{len(Node.calls)} node reads, all with the binary identity", flush=True)
    logs = [path.read_text(errors="replace") for path in OUTPUT.glob("inbox-*.log")]
    assert any("agency-desktop [" in text for text in logs), "a development run writes GPUI's log on standard error"
    assert all(captured), f"{captured.count(False)} of {len(captured)} states did not draw"


if __name__ == "__main__":
    main()
