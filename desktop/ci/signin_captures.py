"""Sign the real app in against a disposable node, inside the CI X display, and capture each state of the sign-in.

The browser step is driven here: a stand-in `xdg-open` records the address the app opens, and this script comes
back to the app's loopback port with the code, as the node's page would. The secret store is a real one (a
Secret Service on the session bus); one start has none, to capture the machine that cannot keep a sign-in."""
import os
import pathlib
import subprocess
import tempfile
import time
import urllib.parse
import urllib.request

import inbox_captures as base
import signin_node
from signin_node import CODE, TOKEN, SignInNode

OUTPUT = base.OUTPUT
BINARY = base.BINARY
CENTRE = 500


def say(text):
    print(text, flush=True)


def until(done, seconds=30, what="the app"):
    for _ in range(seconds * 10):
        if done():
            return
        time.sleep(0.1)
    raise AssertionError(f"{what} did not get there in {seconds} s")


def start_keyring():
    """An unlocked Secret Service with an empty password, on this session's bus."""
    subprocess.run(["gnome-keyring-daemon", "--unlock", "--components=secrets", "--daemonize"],
                   input=b"\n", check=True, capture_output=True)


def same_picture(first, second):
    """Whether two pictures of the window show the same state. A button still fading from hovered to plain, or
    a letter drawn a shade differently, is not another state: only a few pixels may differ."""
    result = subprocess.run(["compare", "-fuzz", "5%", "-metric", "AE", str(first), str(second), "null:"],
                            capture_output=True, text=True)
    return int(float(result.stderr.split()[0])) <= 60


class Browser:
    """A stand-in `xdg-open` that records the address the app opens, found first on the app's PATH."""

    def __init__(self, folder):
        self.record = folder / "opened.txt"
        self.bin = folder / "bin"
        self.bin.mkdir()
        script = self.bin / "xdg-open"
        script.write_text(f'#!/bin/sh\necho "$1" >> "{self.record}"\n')
        script.chmod(0o755)

    def opened(self):
        return self.record.read_text().split() if self.record.exists() else []

    def forget(self):
        self.record.unlink(missing_ok=True)

    def come_back(self):
        """What the browser does after the person signs in at the node: the loopback callback, with the code."""
        until(lambda: len(self.opened()) == 1, what="the browser being opened")
        url = urllib.parse.urlsplit(self.opened()[0])
        query = urllib.parse.parse_qs(url.query)
        assert url.path == "/app/handoff" and query["via"] == ["loopback"], url
        callback = f"http://127.0.0.1:{query['port'][0]}/callback?code={CODE}&state={query['state'][0]}"
        urllib.request.urlopen(callback, timeout=10).read()


class App:
    """One start of the app for a node, in one language."""

    def __init__(self, address, locale, browser, name, has_store=True):
        self.name, self.locale = name, locale
        env = dict(os.environ, PATH=f"{browser.bin}:{os.environ['PATH']}")
        if not has_store:
            env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=/nonexistent"
        self.log = (OUTPUT / f"signin-{name}-{locale}.log").open("w")
        self.process = subprocess.Popen([str(BINARY), "--node", address, "--language", locale],
                                        stdout=self.log, stderr=subprocess.STDOUT, env=env)
        self.window = base.window_for(self.process)
        assert base.first_frame(self.window, self.picture("first")), f"{name} drew nothing"
        base.command("xdotool", "windowfocus", "--sync", self.window)
        self.away()

    def away(self):
        """The pointer off every control: a button under it is drawn as hovered, which is another picture."""
        base.command("xdotool", "mousemove", "--window", self.window, "20", "20")

    def picture(self, name):
        return OUTPUT / f"signin-{self.name}-{name}-{self.locale}.png"

    def look(self, name):
        """A picture of the window now, quickly."""
        path = self.picture(name)
        base.command("import", "-window", self.window, str(path))
        return path

    def settled(self, name):
        """A picture of the window once it has stopped changing."""
        self.away()
        time.sleep(1.5)
        path = self.picture(name)
        assert base.is_painted(self.window, path), f"{path.name} stayed one colour"
        return path

    def press(self, has_effect):
        """Click down the column the control stands in, from the top, until the click had its effect. The control
        is one button under the sentence, whose line count changes with the state and the language."""
        for y in range(240, 560, 14):
            base.command("xdotool", "mousemove", "--window", self.window, str(CENTRE), str(y), "click", "1")
            self.away()
            time.sleep(0.4)
            if has_effect():
                return
        raise AssertionError(f"{self.name}: no click on the control had its effect")

    def stop(self):
        self.process.terminate()
        self.process.wait(timeout=10)
        self.log.close()
        assert TOKEN not in pathlib.Path(self.log.name).read_text(errors="replace"), "the token is in the log"


def reset(browser):
    SignInNode.loopback_is_on, SignInNode.token_is_revoked = True, False
    SignInNode.challenges.clear(), SignInNode.redeems.clear(), SignInNode.reads.clear()
    browser.forget()


def invitation_waiting_cancelled(address, locale, browser):
    """The invitation, the wait for the browser, and a cancel that is the invitation again with nothing redeemed."""
    app = App(address, locale, browser, "invitation")
    fresh = app.settled("fresh")
    app.press(lambda: len(browser.opened()) == 1)
    waiting = app.settled("waiting")
    assert not same_picture(fresh, waiting)
    app.press(lambda: not same_picture(waiting, app.look("poll")))
    assert same_picture(fresh, app.settled("cancelled")), "a cancel is the invitation again"
    assert SignInNode.redeems == [] and len(browser.opened()) == 1
    app.stop()
    say(f"{locale}: the invitation, the wait for the browser, and a cancel that redeemed nothing")
    return fresh


def sign_in_and_start_again(address, locale, browser):
    """A sign-in through the browser reads the inbox with the token; a later start finds the kept token."""
    browser.forget()
    app = App(address, locale, browser, "signing-in")
    app.press(lambda: len(browser.opened()) == 1)
    browser.come_back()
    until(lambda: SignInNode.reads, what="the inbox read with the token")
    app.settled("inbox")
    assert SignInNode.redeems == [True], SignInNode.redeems
    assert all(token == TOKEN for _, token in SignInNode.reads), "a read without the token"
    app.stop()
    say(f"{locale}: signed in; the token read the inbox")
    reads, opened = len(SignInNode.reads), len(browser.opened())
    app = App(address, locale, browser, "restarted")
    until(lambda: len(SignInNode.reads) > reads, what="the kept token being used")
    assert len(browser.opened()) == opened, "a kept token opens no browser"
    app.stop()
    say(f"{locale}: a later start read the inbox with the kept token, and opened no browser")


def expired_and_forgotten(address, locale, browser, fresh):
    """A token the node sends back is told as expired and forgotten: the next start is the invitation."""
    SignInNode.token_is_revoked = True
    reads = len(SignInNode.reads)
    app = App(address, locale, browser, "expired")
    until(lambda: len(SignInNode.reads) > reads, what="the read with the revoked token")
    assert not same_picture(fresh, app.settled("state"))
    app.stop()
    SignInNode.reads.clear()
    app = App(address, locale, browser, "forgotten")
    assert same_picture(fresh, app.settled("state")), "the next start is the invitation"
    assert SignInNode.reads == [], "nothing is read without a token"
    app.stop()
    say(f"{locale}: a token the node sent back is told as expired and forgotten")


def states_without_a_sign_in(address, locale, browser, fresh):
    """A node that does not sign the app in opens no browser; a machine with no secret store cannot sign in."""
    SignInNode.loopback_is_on = False
    opened = len(browser.opened())
    app = App(address, locale, browser, "not-set-up")
    app.press(lambda: not same_picture(fresh, app.look("poll")))
    app.settled("state")
    assert len(browser.opened()) == opened, "no browser for a node that does not sign the app in"
    app.stop()
    SignInNode.loopback_is_on = True
    app = App(address, locale, browser, "no-store", has_store=False)
    assert not same_picture(fresh, app.settled("state"))
    app.stop()
    say(f"{locale}: a node that does not sign the app in, and a machine with no secret store")


def main():
    OUTPUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as runtime:
        # The keyring daemon puts its control socket there; the runner has no login session to give one.
        os.chmod(runtime, 0o700)
        os.environ.setdefault("XDG_RUNTIME_DIR", runtime)
        run()


def run():
    start_keyring()
    server, address = signin_node.start()
    with tempfile.TemporaryDirectory() as temp:
        browser = Browser(pathlib.Path(temp))
        try:
            for locale in ["en", "ja"]:
                reset(browser)
                fresh = invitation_waiting_cancelled(address, locale, browser)
                sign_in_and_start_again(address, locale, browser)
                expired_and_forgotten(address, locale, browser, fresh)
                states_without_a_sign_in(address, locale, browser, fresh)
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    main()
