"""Capture the real app against a disposable discovery server, inside the CI X display."""
import http.server
import json
import os
import pathlib
import subprocess
import threading
import time
import tomllib

assert os.environ.get("CI") == "true", "Native captures run in hosted CI only"
ROOT = pathlib.Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "artifacts"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
BINARY = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "agency-desktop"


class Discovery(http.server.BaseHTTPRequestHandler):
    state = "compatible"
    calls = []

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.calls.append((self.path, self.headers.get("x-agency-client"),
                           self.headers.get("x-agency-client-api")))
        state = self.state
        if state == "checking":
            time.sleep(5)
        body = {"capabilities": [], "contracts": {"clientApi": {"oldest": 1, "current": 1}}}
        if state == "update-app":
            body["oldestApp"] = {"linux": "999999.0.0", "windows": "999999.0.0"}
        if state == "update-node":
            body["contracts"]["clientApi"] = {"oldest": 0, "current": 0}
        code = {"unreported": 404, "failed": 503}.get(state, 200)
        data = json.dumps(body).encode()
        try:
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass


def server():
    for port in range(4700, 4800):
        try:
            return http.server.ThreadingHTTPServer(("127.0.0.1", port), Discovery)
        except OSError:
            continue
    raise AssertionError("No disposable test port is free")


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
    """Save the window and say whether it shows more than one colour.

    A resize asks the app to draw again, and the X server shows the window's
    background until that frame arrives, so one look can catch an empty window.
    """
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


def launch_and_save(address, locale, width, name, log):
    """Start the app once, size its window and save it; say whether it drew."""
    before = len(Discovery.calls)
    app = subprocess.Popen([str(BINARY), "--development-node", address, "--language", locale],
                           stdout=log, stderr=subprocess.STDOUT)
    try:
        window = window_for(app)
        if not first_frame(window, OUTPUT / f"{name}.png"):
            say_dropped(name, log)
            return False
        command("xdotool", "windowfocus", "--sync", window)
        command("xdotool", "mousemove", "--window", window, "20", "20")
        # The window opens at 1000 x 720: a narrower capture is one change of size, and the full width none.
        if width != 1000:
            command("xdotool", "windowsize", "--sync", window, str(width), "720")
        time.sleep(1.5)
        painted = is_painted(window, OUTPUT / f"{name}.png")
        say_dropped(name, log)
        assert Discovery.calls[before:] == [("/api/about", f"linux/{VERSION}", "1")]
        return painted
    finally:
        app.terminate()
        app.wait(timeout=10)


def capture(node, state, locale, width):
    """Capture one state. The hosted X server now and then shows a window that
    never draws; such a start is named in the log and the app starts again,
    at most three times in all."""
    Discovery.state = state
    name = f"startup-{state}-{locale}-{width}"
    address = f"http://127.0.0.1:{node.server_port}"
    with (OUTPUT / f"{name}.log").open("w") as log:
        for attempt in range(1, 4):
            if launch_and_save(address, locale, width, name, log):
                break
            print(f"{name}: start {attempt} showed one colour for 5 s", flush=True)
        else:
            raise AssertionError(f"{name}.png stayed one colour in three starts: the app did not draw")
    print(f"Captured {name}; only discovery read with the binary identity", flush=True)


def main():
    node = server()
    thread = threading.Thread(target=node.serve_forever, daemon=True)
    thread.start()
    try:
        for locale in ["en", "ja"]:
            for state in ["checking", "compatible", "unreported", "failed", "update-app", "update-node"]:
                capture(node, state, locale, 1000)
            for state in ["update-app", "update-node"]:
                capture(node, state, locale, 390)
    finally:
        node.shutdown()
        node.server_close()
        thread.join()


if __name__ == "__main__":
    main()
