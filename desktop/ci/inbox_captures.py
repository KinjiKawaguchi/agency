"""Capture the production inbox list against a disposable node serving the public fixtures, inside the CI X display."""
import http.server
import json
import os
import pathlib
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


def launch_and_save(address, locale, theme, width, name, log, before_save):
    app = subprocess.Popen([str(BINARY), "--development-node", address, "--language", locale,
                            "--appearance", theme, "--development-account", "alice"],
                           stdout=log, stderr=subprocess.STDOUT)
    try:
        window = window_for(app)
        command("xdotool", "windowfocus", "--sync", window)
        command("xdotool", "mousemove", "--window", window, "20", "20")
        command("xdotool", "windowsize", "--sync", window, str(width), "821")
        command("xdotool", "windowsize", "--sync", window, str(width), "820")
        time.sleep(2)
        before_save(window)
        return is_painted(window, OUTPUT / f"{name}.png")
    finally:
        app.terminate()
        app.wait(timeout=10)


def capture(address, state, locale, theme, width, before_save=lambda _: None):
    """Capture one state; a start whose window never draws is named in the log and started again, at most three times."""
    Node.state = state
    name = f"inbox-{state}-{locale}-{theme}-{width}"
    with (OUTPUT / f"{name}.log").open("w") as log:
        for attempt in range(1, 4):
            if launch_and_save(address, locale, theme, width, name, log, before_save):
                break
            print(f"{name}: start {attempt} showed one colour for 5 s", flush=True)
        else:
            raise AssertionError(f"{name}.png stayed one colour in three starts: the app did not draw")
    print(f"Captured {name}", flush=True)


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
    try:
        for locale in ["en", "ja"]:
            for theme in ["light", "dark"]:
                for width in [390, 1000, 1560]:
                    capture(address, "ready", locale, theme, width)
            for state in ["loading", "empty", "refused", "other"]:
                capture(address, state, locale, "light", 1000)
            capture(closed, "unreachable", locale, "light", 1000)
            capture(address, "kept", locale, "light", 1000, read_again_after_failing)
    finally:
        node.shutdown()
        node.server_close()
        thread.join()
    identities = {(client, api) for _, client, api in Node.calls}
    assert identities == {IDENTITY}, identities
    print(f"{len(Node.calls)} node reads, all with the binary identity", flush=True)


if __name__ == "__main__":
    main()
