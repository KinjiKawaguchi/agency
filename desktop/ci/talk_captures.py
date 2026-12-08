"""Open talk in the real app against a disposable node that lists agents, inside the CI X display, and capture it.

The app is signed in through the browser step as signin_captures.py does, and the node it reads answers the list of
agents of the account. Four states are captured in each language: the inbox with the rail that leads to talk, the list
of agents, the page of a node that does not answer (talk stays in the rail, with the read to be made again), and the
inbox of a node that has no talk (no rail, and nothing that says talk exists)."""
import copy
import http.server
import json
import os
import pathlib
import tempfile
import threading
import time
import urllib.parse

import inbox_captures as base
import signin_captures as sign
from signin_node import SignInNode, TOKEN

SAMPLE = base.ROOT.parent / "testdata" / "conversation-list.sample.json"
ABOUT = base.ROOT.parent / "testdata" / "about.sample.json"
RAIL_COLUMN = 48


def agents():
    """The sample list with the node's own counts of the replies not read. A count is of the agent's replies after the
    read mark, so an agent whose conversation has no entry (the designer) has none: two for the lead, none for the other
    two."""
    answer = json.loads(SAMPLE.read_text())
    for agent, unread in zip(answer["agents"], [2, 0, 0]):
        assert unread == 0 or "last" in agent, "a count of replies needs a conversation with entries"
        agent["unread"] = unread
    return answer


class TalkNode(SignInNode):
    """The sign-in node that also lists the agents the account may talk to."""
    has_talk = True
    is_down = False
    list_reads = []

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        if path == "/api/about":
            about = copy.deepcopy(json.loads(ABOUT.read_text()))
            if not self.has_talk:
                about["capabilities"] = [name for name in about["capabilities"] if name != "agentMessages"]
            return self.respond(200, about)
        if path == "/api/conversations":
            self.list_reads.append(self.headers.get("cf-access-token"))
            if self.headers.get("cf-access-token") != TOKEN:
                return self.respond(302, {}, [("Location", "/cdn-cgi/access/login")])
            return self.respond(503 if self.is_down else 200, {"error": "down"} if self.is_down else agents())
        super().do_GET()


def start():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), TalkNode)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_port}"


def say(text):
    print(text, flush=True)


class Window(sign.App):
    """The app for the node, which writes its pictures as `talk-<name>-<language>.png`."""

    def picture(self, name):
        return base.OUTPUT / f"talk-{self.name}-{name}-{self.locale}.png"

    def away(self):
        """The pointer off every control, in the corner of the window the rail and the page leave blank: the rail is
        at the left, where the sign-in's corner would hover a button."""
        base.command("xdotool", "mousemove", "--window", self.window, "990", "710")

    def open_talk(self, before):
        """Click down the rail's column, from the top, until the window is another picture than `before`: the inbox's
        entry comes first and is already the page, so the click that has an effect is the one on talk."""
        for y in range(20, 200, 12):
            base.command("xdotool", "mousemove", "--window", self.window, str(RAIL_COLUMN), str(y), "click", "1")
            self.away()
            time.sleep(0.4)
            if not sign.same_picture(before, self.look("poll")):
                return
        raise AssertionError(f"{self.name}: no click in the rail opened talk")


def reset(browser):
    sign.reset(browser)
    TalkNode.has_talk, TalkNode.is_down = True, False
    TalkNode.list_reads.clear()


def sign_in(address, locale, browser):
    """The sign-in through the browser, which keeps the token for the starts that follow."""
    app = Window(address, locale, browser, "sign-in")
    app.press(lambda: len(browser.opened()) == 1)
    browser.come_back()
    sign.until(lambda: SignInNode.reads, what="the inbox read with the token")
    app.stop()


def rail_and_list(address, locale, browser):
    """The inbox of a node with talk has the rail; talk is the list of agents, read with the token."""
    reads = len(TalkNode.list_reads)
    app = Window(address, locale, browser, "rail")
    sign.until(lambda: len(TalkNode.list_reads) > reads, what="the list of agents being read")
    inbox = app.settled("inbox")
    app.open_talk(inbox)
    listed = app.settled("list")
    assert not sign.same_picture(inbox, listed)
    assert set(TalkNode.list_reads) == {TOKEN}, "a read of the list without the token"
    app.stop()
    say(f"{locale}: the rail, and the list of agents")


def node_that_is_down(address, locale, browser):
    """The list could not be read: talk is still in the rail, and its page says so, with the read to be made again."""
    TalkNode.is_down = True
    reads = len(TalkNode.list_reads)
    app = Window(address, locale, browser, "down")
    sign.until(lambda: len(TalkNode.list_reads) > reads, what="the list of agents being read")
    inbox = app.settled("inbox")
    app.open_talk(inbox)
    app.settled("failed")
    app.stop()
    TalkNode.is_down = False
    say(f"{locale}: a node that does not answer keeps talk in the rail")


def node_without_talk(address, locale, browser, with_rail):
    """A node that does not list agentMessages: the inbox alone, in a window the rail does not narrow."""
    TalkNode.has_talk = False
    reads, inbox_reads = len(TalkNode.list_reads), len(SignInNode.reads)
    app = Window(address, locale, browser, "no-talk")
    sign.until(lambda: len(SignInNode.reads) > inbox_reads, what="the inbox being read")
    without = app.settled("inbox")
    assert not sign.same_picture(with_rail, without), "the rail is drawn for a node that has no talk"
    assert len(TalkNode.list_reads) == reads, "the list is not asked of a node that does not offer it"
    app.stop()
    TalkNode.has_talk = True
    say(f"{locale}: a node without talk has no rail")


def forget_token(address, locale, browser):
    """The node sends the token back, which the app forgets: the next language starts at the invitation."""
    SignInNode.token_is_revoked = True
    reads = len(SignInNode.reads)
    app = Window(address, locale, browser, "forgotten")
    sign.until(lambda: len(SignInNode.reads) > reads, what="the read with the revoked token")
    time.sleep(1.5)
    app.stop()
    say(f"{locale}: the token is forgotten")


def main():
    base.OUTPUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as runtime:
        os.chmod(runtime, 0o700)
        os.environ.setdefault("XDG_RUNTIME_DIR", runtime)
        run()


def run():
    sign.start_keyring()
    server, address = start()
    with tempfile.TemporaryDirectory() as temp:
        browser = sign.Browser(pathlib.Path(temp))
        try:
            for locale in ["en", "ja"]:
                reset(browser)
                sign_in(address, locale, browser)
                rail_and_list(address, locale, browser)
                node_that_is_down(address, locale, browser)
                node_without_talk(address, locale, browser, base.OUTPUT / f"talk-rail-inbox-{locale}.png")
                forget_token(address, locale, browser)
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    main()
