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
    """The viewer, with changes held for the root key unless the inbox is to be empty."""
    body = fixture("me.json")
    body["rootChanges"] = [] if state == "empty" else fixture("me-root-changes.json")["rootChanges"]
    return body


def team(mine):
    body = fixture("team-snapshot-local.json")
    body["mine"] = mine
    body["view"]["requests"][0]["thread"] = [
        {"from": "lead", "text": "The key is ready to make once you agree.", "at": "2026-01-02T00:00:00Z"}]
    return body


class Node(http.server.BaseHTTPRequestHandler):
    state = "ready"
    calls = []

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.calls.append((self.path, self.headers.get("x-agency-client"),
                           self.headers.get("x-agency-client-api")))
        state = self.state
        code, body = 200, None
        if self.path == "/api/about":
            body = {"capabilities": [], "contracts": {"clientApi": {"oldest": 1, "current": 1}}}
        elif state == "loading":
            time.sleep(30)
        elif state == "refused":
            code = 403
        elif state == "other":
            code = 503
        elif self.path == "/api/me":
            body = me(state)
        elif self.path == "/api/orgs/acme/teams/app/view":
            body = team([] if state == "empty" else ["r-1", "r-2"])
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


def describe_stall(app, log):
    """Write what a start that never drew is doing: its threads twice, a second apart, and their stacks."""
    log.write("threads:\n" + "\n".join(threads(app.pid)) + "\n")
    time.sleep(1)
    log.write("a second later:\n" + "\n".join(threads(app.pid)) + "\n")
    if not shutil.which("gdb"):
        subprocess.run(["sudo", "-n", "apt-get", "install", "-y", "-qq", "gdb"], stdout=log, stderr=log)
    stacks = subprocess.run(["sudo", "-n", "gdb", "-p", str(app.pid), "-batch", "-ex", "thread apply all bt 40"],
                            capture_output=True, text=True, timeout=120)
    log.write(stacks.stdout + stacks.stderr)
    log.flush()


def launch_and_save(address, locale, theme, width, name, log, before_save):
    app = subprocess.Popen([str(BINARY), "--development-node", address, "--language", locale,
                            "--appearance", theme, "--development-account", "alice"],
                           stdout=log, stderr=subprocess.STDOUT)
    try:
        window = window_for(app)
        if not first_frame(window, OUTPUT / f"{name}.png"):
            say_dropped(name, log)
            describe_stall(app, log)
            return False
        command("xdotool", "windowfocus", "--sync", window)
        command("xdotool", "mousemove", "--window", window, "20", "20")
        # The window opens at 1000 x 720, so this is always one change of size, never two in a row.
        command("xdotool", "windowsize", "--sync", window, str(width), "820")
        time.sleep(2)
        before_save(window)
        painted = is_painted(window, OUTPUT / f"{name}.png")
        say_dropped(name, log)
        if not painted:
            describe_stall(app, log)
        return painted
    finally:
        app.terminate()
        app.wait(timeout=10)


def capture(address, state, locale, theme, width, before_save=lambda _: None):
    """Capture one state; a start whose window never draws is described in its log and started again, at most
    three times. Says whether the state was captured, so that every state is tried before the run fails."""
    Node.state = state
    name = f"inbox-{state}-{locale}-{theme}-{width}"
    with (OUTPUT / f"{name}.log").open("w") as log:
        for attempt in range(1, 4):
            if launch_and_save(address, locale, theme, width, name, log, before_save):
                break
            print(f"{name}: start {attempt} showed one colour for 5 s", flush=True)
        else:
            print(f"{name}.png stayed one colour in three starts: the app did not draw (see {name}.log)", flush=True)
            return False
    print(f"Captured {name}", flush=True)
    return True


def read_again_after_failing(window):
    """Fail the next read, then press the heading's "Read again" (top right of the 720 px column at 1000 px)."""
    Node.state = "other"
    command("xdotool", "mousemove", "--window", window, "800", "32", "click", "1")
    time.sleep(2)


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
            for theme in ["light", "dark"]:
                for width in [390, 1000, 1560]:
                    captured.append(capture(address, "ready", locale, theme, width))
            for state in ["loading", "empty", "refused", "other"]:
                captured.append(capture(address, state, locale, "light", 1000))
            captured.append(capture(closed, "unreachable", locale, "light", 1000))
            captured.append(capture(address, "kept", locale, "light", 1000, read_again_after_failing))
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
