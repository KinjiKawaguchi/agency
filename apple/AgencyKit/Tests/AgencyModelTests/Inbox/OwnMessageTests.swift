import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A message of a thread is the reader's own exactly when its `by` is the reader's account id (`docs/protocol.md`, the team's view), never by comparing the runtime's name of who it
/// is from with the viewer's: one name can stand for more than one member, and a reader the team does not address still decides for the parties they answer for.
@Suite("The messages that are the reader's own")
struct OwnMessageTests {
    private func message(from: String, by: String?, text: String) -> [String: Any] {
        var entry: [String: Any] = ["from": from, "text": text, "at": "2026-11-24T13:00:00Z"]
        if let by { entry["by"] = by }
        return entry
    }

    private func item(viewer: String?, reader: String?, thread: [[String: Any]]) throws -> DeskItem {
        let request: [String: Any] = [
            "id": "a", "kind": "proposal", "title": "Pick a date", "context": "", "from": "lead", "createdAt": "2026-11-24T12:00:00Z", "blocks": [],
            "options": [], "answerWith": ["kind": "answer", "target": "a"], "thread": thread,
        ]
        let team = Teams.team(viewer: viewer, reader: reader, mine: ["a"], addRequests: [request])
        return try #require(Desk.openItems([team]).first { $0.request.id == "a" })
    }

    @Test("two members whose decisions the runtime names the same are told apart by `by`: only the reader's own is theirs")
    func sharedRuntimeName() throws {
        let thread = [
            message(from: "owner", by: Teams.reader, text: "mine"),
            message(from: "owner", by: "bob", text: "another member's, sent under the same name"),
            message(from: "lead", by: nil, text: "the team's"),
        ]
        let item = try item(viewer: "owner", reader: Teams.reader, thread: thread)
        #expect(item.threadIsFromViewer == [true, false, false], "a name the two share is no sign of who decided")
        #expect(item.replyCount == 2)
        let feed = PostFeed(item: item)
        #expect(feed.shown.map(\.isFromViewer) == [false, false, true])
        #expect(feed.shown.map(\.who).last == Ja.InboxItem.you && feed.shown[1].who != Ja.InboxItem.you)
    }

    @Test("an answer made for a seat, in a team that does not address the reader, is still the reader's own")
    func seatWithoutViewer() throws {
        let thread = [message(from: "seat", by: Teams.reader, text: "answered for the seat"), message(from: "seat", by: "bob", text: "another member's")]
        let item = try item(viewer: nil, reader: Teams.reader, thread: thread)
        #expect(item.threadIsFromViewer == [true, false])
    }

    @Test("a message that carries no `by`, a `by` of someone else, and a team read by no account are none of them the reader's own")
    func notOwn() throws {
        let thread = [message(from: "owner", by: nil, text: "no by"), message(from: "owner", by: Teams.reader, text: "by the reader")]
        #expect(try item(viewer: "owner", reader: Teams.reader, thread: thread).threadIsFromViewer == [false, true], "the runtime's name is not the proof")
        #expect(try item(viewer: "owner", reader: "carol", thread: thread).threadIsFromViewer == [false, false], "read by another account")
        #expect(try item(viewer: "owner", reader: nil, thread: thread).threadIsFromViewer == [false, false], "no account says no one's")
    }

    @Test("the reader is the account that read the team: the one reader of teams puts the account id into what it hands over")
    func readerIsStamped() async throws {
        let me = try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[{"id":"web","label":"Web","location":"local","viewer":"owner"}]}]}"#.utf8))
        let source = StampedTeams(me: me)
        var read: [Team] = []
        await TeamReader.read(me.orgs, readBy: me.account.id, from: source, retry: .never) { _, result in
            if case .success(let snapshot) = result { read.append(Team(snapshot: snapshot)) }
        }
        #expect(read.map(\.reader) == ["alice"])
    }

    @Test("the reader is never read from the node's answer, and naming the team keeps it")
    func readerIsNotOnTheWire() throws {
        var answer = try Fixture.object("team-snapshot-local")
        answer["reader"] = "mallory"
        let decoded = try JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: answer))
        #expect(decoded.reader == nil, "a node that sends a `reader` does not say who the reader is")
        #expect(decoded.read(by: "alice").labeled("Web").reader == "alice")
    }

    @Test("the wire carries `by` as the member's id, and a message without it has none")
    func wire() throws {
        let json = #"[{"from":"owner","text":"x","at":"2026-11-24T13:00:00Z","by":"alice"},{"from":"lead","text":"y","at":"2026-11-24T13:00:00Z"}]"#
        let messages = try JSONDecoder().decode([ThreadMessage].self, from: Data(json.utf8))
        #expect(messages.map(\.by) == ["alice", nil])
    }
}

private struct StampedTeams: TeamSnapshotSource {
    let me: Me
    func me() async throws -> Me { me }
    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot { Teams.snapshot(reader: nil) }
}
