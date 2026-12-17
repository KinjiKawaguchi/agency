import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("The posts of an open request")
struct PostFeedTests {
    /// A request whose thread alternates between the owner and the one who drafted it, `count` messages in all, oldest first.
    private func item(messages count: Int, choiceOnFirst: Bool = false, id: String = "a") -> DeskItem {
        let thread: [[String: Any]] = (0..<count).map { index in
            var message: [String: Any] = ["from": index.isMultiple(of: 2) ? "owner" : "lead", "text": "post \(index)", "at": String(format: "2026-11-24T%02d:00:00Z", 13 + index % 8)]
            if index.isMultiple(of: 2) { message["by"] = Teams.reader }
            if choiceOnFirst, index == 0 { message["choice"] = "yes" }
            return message
        }
        let request: [String: Any] = [
            "id": id, "kind": "proposal", "title": "Pick a date", "context": "What this is about.", "from": "lead", "createdAt": "2026-11-24T12:00:00Z", "blocks": [],
            "options": [], "answerWith": ["kind": "answer", "target": id], "thread": thread,
        ]
        return Desk.openItems([Teams.team(mine: [id], addRequests: [request])]).first { $0.request.id == id }!
    }

    @Test("the newest post is first and the drafter's explanation is last and apart, and a message of the owner's says it is theirs")
    func order() {
        let feed = PostFeed(item: item(messages: 3))
        #expect(feed.shown.map(\.text) == ["post 2", "post 1", "post 0"])
        #expect(feed.first.text == "What this is about." && feed.first.who == "Lead")
        #expect(feed.shown.map(\.who) == [Ja.InboxItem.you, "Lead", Ja.InboxItem.you])
        #expect(feed.shown.map(\.isFromViewer) == [true, false, true])
    }

    @Test("a request with no message has only its explanation, and no way to a first post that is already there")
    func alone() {
        let feed = PostFeed(item: item(messages: 0))
        #expect(feed.shown.isEmpty && feed.hiddenCount == 0 && !feed.hasJump && !feed.canFold)
        #expect(feed.first.text == "What this is about.")
    }

    @Test("only the newest six are shown, the rest are counted as folded, and a long exchange has a way to the first explanation")
    func folded() {
        let six = PostFeed(item: item(messages: 6))
        #expect(six.shown.count == 6 && six.hiddenCount == 0 && !six.hasJump)
        let seven = PostFeed(item: item(messages: 7))
        #expect(seven.shown.map(\.text) == ["post 6", "post 5", "post 4", "post 3", "post 2", "post 1"])
        #expect(seven.hiddenCount == 1 && seven.hasJump && !seven.canFold)
        let many = PostFeed(item: item(messages: 31))
        #expect(many.shown.count == 6 && many.hiddenCount == 25)
    }

    @Test("asking for the older ones shows all of them, newest first, and they can be folded again")
    func expanded() {
        let many = PostFeed(item: item(messages: 12), isExpanded: true)
        #expect(many.shown.count == 12 && many.hiddenCount == 0 && many.canFold && many.hasJump)
        #expect(many.shown.first?.text == "post 11" && many.shown.last?.text == "post 0")
        #expect(!PostFeed(item: item(messages: 4), isExpanded: true).canFold, "nothing was folded, nothing to fold")
    }

    @Test("a message that was a decision carries what was chosen")
    func choice() {
        let feed = PostFeed(item: item(messages: 1, choiceOnFirst: true))
        #expect(feed.shown.first?.choice == "yes")
    }

    @Test("the heading of a request is the one the setting puts its kind under, and a request of someone else has none")
    func heading() {
        #expect(InboxKindGroups.heading(of: item(messages: 0)) == "判断が必要")
        let others = Desk.openItems([Teams.team(addRequests: [Teams.request(to: "frontend")])]).first { $0.group == .others }!
        #expect(InboxKindGroups.heading(of: others) == nil)
        let joined = [InboxKindGroup(kinds: [.decision, .question], heading: "返事が必要")]
        #expect(InboxKindGroups.heading(of: item(messages: 0), in: joined) == "返事が必要")
    }

    @Test("a comment the node has not taken yet stands at the top as the owner's own post, newest first, with its place read out of its first line")
    func pending() throws {
        let envelope = { (number: Int, text: String) in
            DecisionEnvelope(id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "a", text: text, choice: nil, account: "alice", at: "2026-11-24T20:00:00Z")
        }
        let comments = [(1, "一つ目", 1_800_000_000.0), (2, "二つ目", 1_800_000_060.0)].map { number, text, seconds in
            PendingDecision(
                itemID: "acme:app:a", signed: SignedDecision(envelope: envelope(number, text), signer: "d-1", signature: "c2ln", title: nil, choiceLabel: nil),
                isComment: true, createdAt: Date(timeIntervalSince1970: seconds)
            )
        }
        let feed = PostFeed(item: item(messages: 2), pending: comments)
        #expect(feed.shown.map(\.text) == ["二つ目", "一つ目", "post 1", "post 0"])
        #expect(feed.shown.map(\.isFromViewer) == [true, true, false, true])
        #expect(Set(feed.all.map(\.id)).count == feed.all.count, "every post has its own id")
        #expect(PostFeed(item: item(messages: 2)).shown.map(\.text) == ["post 1", "post 0"], "without one the thread is the node's")
    }
}
