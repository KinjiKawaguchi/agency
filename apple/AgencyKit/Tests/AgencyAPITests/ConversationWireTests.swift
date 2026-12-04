import AgencyProtocol
import Foundation
import Testing
@testable import AgencyAPI

@Suite("The conversation answers")
struct ConversationWireTests {
    private func list(_ json: String) throws -> ConversationList { try JSONDecoder().decode(ConversationList.self, from: Data(json.utf8)) }
    private func conversation(_ json: String) throws -> ConversationAnswer { try JSONDecoder().decode(ConversationAnswer.self, from: Data(json.utf8)) }
    private let phone = Date(timeIntervalSince1970: 1_795_521_000)

    private func agent(_ target: String, label: String = "Lead", extra: String = "") -> String {
        #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(target)","label":"\#(label)","isAwaitingReply":false\#(extra)}"#
    }

    @Test("the node's own list is read as it is: agents newest first with team, state, org agent, last entry and whether a reply is awaited, and the teams it could not read")
    func listSample() throws {
        let answer = try JSONDecoder().decode(ConversationList.self, from: Fixtures.sample("conversation-list"))
        #expect(answer.agents.map(\.talkWith) == ["lead", "swe-1", "designer"])
        let lead = answer.agents[0]
        #expect(lead.label == "Lead" && lead.teamLabel == "App" && lead.team == "app" && lead.state == .working && lead.orgAgent == "lead")
        #expect(lead.last?.kind == .reply && lead.isAwaitingReply == false)
        #expect(answer.agents[1].state == .away && answer.agents[1].isAwaitingReply && answer.agents[1].last?.kind == .message)
        #expect(answer.agents[2].state == nil && answer.agents[2].last == nil && answer.agents[2].orgAgent == nil)
        #expect(answer.unavailable == [UnreadTeam(org: "acme", team: "ios")])
        #expect(answer.agents.map(\.id) == ["acme/app/lead", "acme/app/swe-1", "acme/web/designer"])
    }

    @Test("the custodies a team takes are read in the node's words, a newer release's custody is left out, and none named is none")
    func takesCustody() throws {
        func custodies(_ field: String) throws -> [Custody] {
            try list(#"{"agents":[\#(agent("lead", extra: field))],"unavailable":[]}"#).agents[0].takesCustody
        }
        #expect(try custodies(#","takesCustody":["hardware","browser"]"#) == [.hardware, .browser])
        #expect(try custodies(#","takesCustody":["hardware","quantum"]"#) == [.hardware])
        #expect(try custodies(#","takesCustody":["unknown","file"]"#) == [.file], "the word the app keeps for what it does not know is not one the node names")
        #expect(try custodies(#","takesCustody":["file"]"#) == [.file])
        #expect(try custodies("").isEmpty, "a team that takes none leaves the field out")
        #expect(try custodies(#","takesCustody":[]"#).isEmpty)
    }

    @Test("an agent whose target a path could resolve or that does not fit the rule is left out of the list, and the others stay", arguments: ["..", ".", "a.b", "a/b", "-a", "_a", "", "a b"])
    func badTargetLeftOut(target: String) throws {
        let answer = try list(#"{"agents":[\#(agent("lead")),\#(agent(target, label: "Bad")),\#(agent("swe-1"))],"unavailable":[]}"#)
        #expect(answer.agents.map(\.talkWith) == ["lead", "swe-1"])
    }

    @Test("a target of 120 characters is kept and one of 121 is left out")
    func targetLength() throws {
        let answer = try list(#"{"agents":[\#(agent(String(repeating: "a", count: 120))),\#(agent(String(repeating: "a", count: 121)))],"unavailable":[]}"#)
        #expect(answer.agents.count == 1)
    }

    @Test("an agent that is otherwise malformed fails the answer: it is not left out in silence")
    func malformedAgentFails() {
        #expect(throws: (any Error).self) { try list(#"{"agents":[{"org":"acme","team":"app","talkWith":"lead","label":"Lead","isAwaitingReply":false}],"unavailable":[]}"#) }
        #expect(throws: (any Error).self) { try list(#"{"agents":[\#(agent("lead"))]}"#) }
    }

    @Test("a state the app does not know is the unknown state, a label shows its hidden characters as ?, and a list with nobody says so only with no unread team")
    func openWords() throws {
        let answer = try list(#"{"agents":[{"org":"acme","team":"app","teamLabel":"A\#u{202E}pp","talkWith":"lead","label":"Le\#u{202E}ad","state":"napping","isAwaitingReply":false}],"unavailable":[{"org":"acme","team":"ios"}]}"#)
        #expect(answer.agents[0].state == .unknown && answer.agents[0].label == "Le?ad" && answer.agents[0].teamLabel == "A?pp")
        #expect(try list(#"{"agents":[],"unavailable":[]}"#).unavailable.isEmpty)
    }

    @Test("the node's own conversation is read as it is, oldest first: messages with where each is, a reply with the messages it answers, and a held reply with no text")
    func conversationSample() throws {
        let answer = try JSONDecoder().decode(ConversationAnswer.self, from: Fixtures.sample("conversation.client"))
        #expect(answer.talkWith == "lead" && answer.label == "Lead" && answer.teamLabel == "App" && answer.state == .working && answer.isAwaitingReply)
        #expect(answer.readAt?.text == "2026-11-29T12:01:32Z")
        #expect(answer.entries.count == 6)
        let states = answer.entries.compactMap { entry -> MessageState? in if case .message(_, _, _, let state, _) = entry { state } else { nil } }
        #expect(states == [.refused, .expired, .delivered, .queued])
        guard case .message(_, _, _, _, let reason) = answer.entries[0] else { Issue.record("the first is a message"); return }
        #expect(reason == "this device cannot write to agents")
        guard case .held(let heldID, _, let answered) = answer.entries[1] else { Issue.record("the second is a held reply"); return }
        #expect(heldID == "c-0009" && answered == ["00112233445566778899aabbccddeeff"])
        guard case .reply(_, _, let text, let inReplyTo) = answer.entries[4] else { Issue.record("the fifth is a reply"); return }
        #expect(text == "The sign-in page is in review (app#12).\nI expect it on main this afternoon." && inReplyTo == ["a0b1c2d3e4f5061728394a5b6c7d8e9f"])
        #expect(answer.entries.map(\.at.text) == answer.entries.map(\.at.text).sorted(), "the node's order is kept")
    }

    @Test("a conversation the node has not read yet has no read time, which is not an empty conversation")
    func notRead() throws {
        let answer = try conversation(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"entries":[]}"#)
        #expect(answer.readAt == nil && answer.entries.isEmpty && answer.state == nil)
    }

    @Test("an entry of a kind the app does not know is left out, a message state it does not know is unknown, and its text and reason show hidden characters as ?")
    func openEntries() throws {
        let answer = try conversation(#"""
        {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"entries":[
          {"kind":"message","id":"a0b1c2d3e4f5061728394a5b6c7d8e9f","at":"2026-11-29T12:00:00Z","text":"one\#u{202E}\ntwo","state":"teleported","reason":"no\#u{200B}pe"},
          {"kind":"voice","id":"v-1","at":"2026-11-29T12:01:00Z"},
          {"kind":"reply","id":"c-1","at":"2026-11-29T12:02:00Z","text":"yes\#u{202E}","inReplyTo":[]}
        ]}
        """#)
        #expect(answer.entries.count == 2)
        guard case .message(_, _, let text, let state, let reason) = answer.entries[0] else { Issue.record("a message"); return }
        #expect(text == "one?\ntwo" && state == .unknown && reason == "no?pe")
        guard case .reply(_, _, let replyText, _) = answer.entries[1] else { Issue.record("a reply"); return }
        #expect(replyText == "yes?")
    }

    @Test("an entry of a known kind that is malformed fails the answer, and so does a target that does not fit the rule", arguments: [
        #""entries":[{"kind":"message","at":"2026-11-29T12:00:00Z","text":"x","state":"queued"}]"#,
        #""entries":[{"kind":"reply","id":"c-1","at":"2026-11-29T12:00:00Z","text":"x"}]"#,
        #""entries":[{"kind":"held","id":"c-1","at":"yesterday","inReplyTo":[]}]"#,
    ])
    func malformedEntryFails(entries: String) {
        let head = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"#
        #expect(throws: (any Error).self) { try conversation(head + entries + "}") }
    }

    @Test("a conversation whose target a path could resolve is refused", arguments: ["..", ".", "a.b", "-a", ""])
    func badConversationTarget(target: String) {
        #expect(throws: (any Error).self) {
            try conversation(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(target)","label":"Lead","isAwaitingReply":false,"entries":[]}"#)
        }
    }

    @Test("the client asks the list, and one conversation by its target quoted into the path")
    func routes() async throws {
        let listText = String(decoding: try Fixtures.sample("conversation-list"), as: UTF8.self)
        let oneText = String(decoding: try Fixtures.sample("conversation.client"), as: UTF8.self)
        let transport = ScriptedTransport([("GET /api/conversations", json(listText)), ("GET /api/orgs/acme/teams/app/conversations/lead", json(oneText))])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        #expect(try await client.conversations().agents.count == 3)
        #expect(try await client.conversation(org: "acme", team: "app", talkWith: "lead").entries.count == 6)
        #expect(transport.requests.map(\.path) == ["/api/conversations", "/api/orgs/acme/teams/app/conversations/lead"])
    }

    @Test("the client makes no request for a target a path could resolve: there is no such conversation", arguments: ["..", ".", "a.b", "a/b", "-a", ""])
    func noRequestForABadTarget(target: String) async {
        let transport = ScriptedTransport([])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        await #expect(throws: NodeError.http(status: 404, message: NodeClient.noSuchConversationMessage)) {
            _ = try await client.conversation(org: "acme", team: "app", talkWith: target)
        }
        #expect(transport.requests.isEmpty)
    }

    @Test("a message is sent signed, to the team's route, with the write token, and the answer says where it is")
    func sendMessage() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/teams/app/messages", json(#"{"outcome":"queued"}"#, status: 202)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        try await client.refreshSession()
        let body = MessageBody(id: "a0b1c2d3e4f5061728394a5b6c7d8e9f", org: "acme", team: "app", to: "lead", text: "Where?", account: "alice", at: "2026-11-24T12:00:00Z")
        let result = try await client.submit(SignedMessage(message: body, signer: "d-1", signature: "c2ln"), org: "acme", team: "app")
        #expect(result.outcome == .queued)
        let post = try #require(transport.requests.last)
        #expect(post.method == "POST" && post.headers["x-agency-token"] == "w-1")
        let sent = String(decoding: try #require(post.body), as: UTF8.self)
        #expect(sent == #"{"message":{"body":\#(try CanonicalJSON.encode(body.json)),"signature":"c2ln","signer":"d-1"}}"#)
    }

    @Test("a read mark goes to the conversation's route with the write token and the entry it stands for, and the node's count is what comes back")
    func readMark() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/teams/app/conversations/lead/read", json(#"{"unread":2}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        try await client.refreshSession()
        #expect(try await client.markConversationRead(org: "acme", team: "app", talkWith: "lead", through: "r-9") == 2)
        let post = try #require(transport.requests.last)
        #expect(post.method == "POST" && post.headers["x-agency-token"] == "w-1")
        #expect(String(decoding: try #require(post.body), as: UTF8.self) == #"{"through":"r-9"}"#)
    }

    @Test("a read mark makes no request for a target a path could resolve", arguments: ["..", ".", "a/b", ""])
    func readMarkBadTarget(target: String) async {
        let transport = ScriptedTransport([])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        await #expect(throws: NodeError.http(status: 404, message: NodeClient.noSuchConversationMessage)) {
            _ = try await client.markConversationRead(org: "acme", team: "app", talkWith: target, through: "r-9")
        }
        #expect(transport.requests.isEmpty)
    }

    @Test("the count a read mark is answered with is a whole number from 0, and anything else is not a count", arguments: [#"{"unread":-1}"#, #"{"unread":1.5}"#, #"{"unread":"2"}"#, #"{}"#, #"{"unread":null}"#])
    func readMarkOddCount(answer: String) throws {
        #expect(throws: (any Error).self) { try JSONDecoder().decode(ConversationUnread.self, from: Data(answer.utf8)) }
        #expect(try JSONDecoder().decode(ConversationUnread.self, from: Data(#"{"unread":0}"#.utf8)).unread == 0)
    }

    @Test("a search goes to its route with the write token, and the words are in the body and never in the address")
    func search() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/conversations/search", json(#"{"agents":[],"unavailable":[]}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        try await client.refreshSession()
        _ = try await client.searchConversations(words: "deploy & \"ship\"")
        let post = try #require(transport.requests.last)
        #expect(post.method == "POST" && post.headers["x-agency-token"] == "w-1")
        #expect(String(decoding: try #require(post.body), as: UTF8.self) == #"{"q":"deploy & \"ship\""}"#)
        #expect(!post.path.contains("deploy"))
    }

    @Test("an agent of a search answer has the newest entry that holds the words, and one that matched by its name has none")
    func hit() throws {
        let answer = try list(#"""
        {"agents":[
         {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"hit":{"id":"r-9","at":"2026-11-29T12:01:32Z","kind":"reply","text":"…the deploy is done"}},
         {"org":"acme","team":"app","teamLabel":"App","talkWith":"swe","label":"SWE","isAwaitingReply":false}],"unavailable":[]}
        """#)
        let found = try #require(answer.agents[0].hit)
        #expect(found.id == "r-9" && found.at.text == "2026-11-29T12:01:32Z" && found.kind == .reply && found.text == "…the deploy is done")
        #expect(answer.agents[1].hit == nil)
    }

    @Test("a hit that lacks a part is left out and the agent is still listed; a kind this app does not know keeps the hit, as the unknown kind", arguments: [
        #"{"id":"r-9","at":"2026-11-29T12:01:32Z","kind":"reply"}"#, #"{"id":"","at":"2026-11-29T12:01:32Z","kind":"reply","text":"x"}"#,
        #"{"id":"r-9","at":"soon","kind":"reply","text":"x"}"#,
    ])
    func oddHit(hit: String) throws {
        let answer = try list(#"{"agents":[{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"hit":\#(hit)}],"unavailable":[]}"#)
        #expect(answer.agents.count == 1 && answer.agents[0].hit == nil)
    }

    @Test("a hit of a kind this app does not know is kept, with the unknown kind")
    func unknownHitKind() throws {
        let answer = try list(#"{"agents":[{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"hit":{"id":"r-9","at":"2026-11-29T12:01:32Z","kind":"teleport","text":"x"}}],"unavailable":[]}"#)
        #expect(answer.agents[0].hit?.kind == .unknown && answer.agents[0].hit?.text == "x")
    }

    @Test("an outcome the app does not know is the unknown outcome, never a success")
    func openOutcome() throws {
        #expect(try JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"teleported"}"#.utf8)).outcome == .unknown)
        #expect(try JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"delivered"}"#.utf8)).outcome == .delivered)
    }
}
