"""The home node of the emulator check of the notices: what the app reads, over HTTPS on this machine's loopback, from state that the check changes.

It answers only what a connect, a notice run and the three places a notice opens read. Everything else is 404, as from a node that does not have it.
"""
import json
import ssl
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

# The name the app is built to admit (AGENCY_ANDROID_APP_LINK_HOST) and the emulator resolves to itself.
HOST = "notices.agency.test"
ADDRESS = f"https://{HOST}"
ORG, TEAM, AGENT = "acme", "app", "coder"
AT = "2026-01-01T00:00:00Z"
# Words that only an agent's reply holds: no notification may carry them, and the opened conversation shows them.
REPLY_WORDS = "zebra words of the reply"
# Words that only the opened request shows.
REQUEST_CONTEXT = "Only the opened request shows this line."


class State:
    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.requests: list[tuple[str, str]] = []
        self.devices: list[tuple[str, str]] = []
        self.unread = 0
        self.reads: list[str] = []

    def add_request(self, identifier: str, title: str) -> None:
        with self.lock:
            self.requests.append((identifier, title))

    def add_device(self, identifier: str, label: str) -> None:
        with self.lock:
            self.devices.append((identifier, label))

    def reply(self) -> None:
        with self.lock:
            self.unread += 1

    def count(self, path: str) -> int:
        with self.lock:
            return self.reads.count(path)


def request_of(identifier: str, title: str) -> dict:
    return {"answerWith": {"kind": "answer", "target": identifier}, "blocks": [], "context": REQUEST_CONTEXT, "createdAt": AT,
            "from": "lead", "id": identifier, "kind": "question", "options": [], "title": title}


def agent_of(**more: object) -> dict:
    return {"org": ORG, "team": TEAM, "teamLabel": "App", "talkWith": AGENT, "label": "Coder", "isAwaitingReply": False, **more}


def answer(state: State, path: str) -> dict | None:
    """The body for a path, or None for a path the node does not have."""
    with state.lock:
        state.reads.append(path)
        requests, devices, unread = list(state.requests), list(state.devices), state.unread
    if path == "/api/about":
        return {"contracts": {"clientApi": {"current": 1, "oldest": 1}}, "capabilities": ["agentMessages", "conversationUnread"], "node": "0.8.0"}
    if path == "/api/me":
        return {"account": {"id": "alice", "label": "Alice"}, "rootChanges": [],
                "orgs": [{"id": ORG, "label": "Acme", "teams": [{"id": TEAM, "label": "App"}]}]}
    if path == "/api/session":
        return {"writeToken": "emulator-write-token", "now": AT}
    if path == f"/api/orgs/{ORG}/teams/{TEAM}/view":
        view = {"org": ORG, "team": TEAM, "label": "App", "generatedAt": AT, "epics": [], "people": [], "work": [],
                "requests": [request_of(*request) for request in requests]}
        return {"view": view, "mine": [identifier for identifier, _ in requests], "waitingOnViewer": [], "source": {"kind": "local"}, "viewer": "owner"}
    if path.startswith("/api/decisions?"):
        return {"entries": []}
    if path == "/api/devices":
        waiting = [{"publicKey": "key-" + identifier, "deviceId": identifier, "pairingCode": "1234-5678", "label": label} for identifier, label in devices]
        return {"orgs": [{"org": ORG, "devices": []}], "requests": waiting}
    if path == "/api/conversations":
        return {"agents": [agent_of(unread=unread, last={"at": AT, "kind": "reply", "text": REPLY_WORDS})], "unavailable": []}
    if path == f"/api/orgs/{ORG}/teams/{TEAM}/conversations/{AGENT}":
        # Without `readAt` the node has not read the team's conversations yet, and the app says it is reading.
        return agent_of(readAt=AT, entries=[{"id": "e-1", "at": AT, "kind": "reply", "text": REPLY_WORDS, "inReplyTo": ["m-1"]}])
    return None


def make_certificates(directory: Path) -> tuple[Path, Path, Path, str]:
    """A certificate authority for this run and the node's certificate signed by it: (ca, certificate, key, the name the system keeps the ca under)."""
    directory.mkdir(parents=True, exist_ok=True)
    ca, ca_key, leaf, leaf_key, request = (directory / name for name in ("ca.pem", "ca.key", "node.pem", "node.key", "node.csr"))
    extensions = directory / "node.ext"
    extensions.write_text(f"subjectAltName=DNS:{HOST}\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n")

    def openssl(*arguments: str) -> str:
        return subprocess.run(["openssl", *arguments], check=True, capture_output=True, text=True).stdout

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "7", "-subj", "/CN=agency-emulator-ca",
            "-addext", "basicConstraints=critical,CA:TRUE", "-keyout", str(ca_key), "-out", str(ca))
    openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", f"/CN={HOST}", "-keyout", str(leaf_key), "-out", str(request))
    openssl("x509", "-req", "-in", str(request), "-CA", str(ca), "-CAkey", str(ca_key), "-CAcreateserial", "-days", "7",
            "-extfile", str(extensions), "-out", str(leaf))
    name = openssl("x509", "-subject_hash_old", "-noout", "-in", str(ca)).strip() + ".0"
    return ca, leaf, leaf_key, name


def serve(state: State, certificate: Path, key: Path, port: int) -> ThreadingHTTPServer:
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self) -> None:  # noqa: N802 (the name the server calls)
            found = answer(state, self.path)
            body = json.dumps(found if found is not None else {"error": "not found"}).encode()
            self.send_response(200 if found is not None else 404)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self) -> None:  # noqa: N802 (the name the server calls)
            with state.lock:
                state.reads.append(f"POST {self.path}")
            self.rfile.read(int(self.headers.get("Content-Length") or 0))
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()

        def log_message(self, format: str, *args: object) -> None:  # noqa: A002 (the base class's name)
            pass

    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(certificate, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server
