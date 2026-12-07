"""A disposable node that signs the desktop app in, for the sign-in's hosted run: the handoff page, the redeem with
its S256 check, and the inbox of the account that signed in, which only the token it handed over reads."""
import base64
import hashlib
import http.server
import json
import threading
import urllib.parse

import inbox_captures as base

CODE = "A" * 43
TOKEN = "T" * 43


class SignInNode(base.Node):
    """What the app asked of the node is kept in the class, for the run to check."""
    loopback_is_on = True
    token_is_revoked = False
    challenges = []
    redeems = []
    reads = []

    def respond(self, code, body, headers=()):
        data = json.dumps(body).encode()
        try:
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            for name, value in headers:
                self.send_header(name, value)
            self.end_headers()
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        if url.path == "/app/handoff":
            query = urllib.parse.parse_qs(url.query)
            if not self.loopback_is_on:
                return self.respond(400, {"error": "access.allowLoopbackSignIn is off"})
            self.challenges.append(query["challenge"][0])
            return self.respond(200, {"page": "sign in"})
        if url.path.startswith("/api/") and url.path != "/api/about":
            token = self.headers.get("cf-access-token")
            self.reads.append((url.path, token))
            if token != TOKEN or self.token_is_revoked:
                return self.respond(302, {}, [("Location", "/cdn-cgi/access/login")])
        super().do_GET()

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = json.loads(self.rfile.read(length) or b"{}")
        digest = hashlib.sha256(body.get("verifier", "").encode()).digest()
        challenge = base64.urlsafe_b64encode(digest).rstrip(b"=").decode()
        is_right = body.get("code") == CODE and challenge in self.challenges
        self.redeems.append(is_right)
        if self.path != "/app/redeem" or not is_right:
            return self.respond(400, {"error": "sign-in failed"})
        self.respond(200, {"token": TOKEN})


def start():
    """The node on a port the system picks: its server and the address the app is given."""
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), SignInNode)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_port}"
