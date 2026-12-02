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


def save_painted(window, path):
    """Save the window once it shows more than one colour.

    A resize asks the app to draw again, and the X server shows the window's
    background until that frame arrives, so a fixed wait can catch an empty
    window. A window that never draws still fails here.
    """
    for _ in range(20):
        command("import", "-window", window, str(path))
        if int(command("identify", "-format", "%k", str(path))) > 1:
            return
        time.sleep(0.5)
    raise AssertionError(f"{path.name} stayed one colour: the app did not draw")


def capture(node, state, locale, width):
    Discovery.state = state
    before = len(Discovery.calls)
    name = f"startup-{state}-{locale}-{width}"
    address = f"http://127.0.0.1:{node.server_port}"
    with (OUTPUT / f"{name}.log").open("w") as log:
        app = subprocess.Popen([str(BINARY), "--development-node", address, "--language", locale],
                               stdout=log, stderr=subprocess.STDOUT)
        try:
            window = window_for(app)
            command("xdotool", "windowfocus", "--sync", window)
            command("xdotool", "windowsize", "--sync", window, str(width), "721")
            command("xdotool", "windowsize", "--sync", window, str(width), "720")
            time.sleep(1.5)
            save_painted(window, OUTPUT / f"{name}.png")
            assert Discovery.calls[before:] == [("/api/about", f"linux/{VERSION}", "1")]
        finally:
            app.terminate()
            app.wait(timeout=10)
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
