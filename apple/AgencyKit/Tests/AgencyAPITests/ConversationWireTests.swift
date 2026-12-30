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

    @Test("a last message with delivery state keeps its place in the conversation list")
    func lastMessageDeliveryState() throws {
        let row = agent("lead", extra: #","unread":2,"last":{"at":"2026-11-29T12:00:00Z","kind":"message","state":"refused"}"#)
        let answer = try list(#"{"agents":[\#(row)],"unavailable":[]}"#)
        let shown = try #require(answer.agents.first)
        #expect(shown.talkWith == "lead" && shown.unread == 2 && shown.last?.kind == .message)
        #expect(shown.last?.at.text == "2026-11-29T12:00:00Z")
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
        guard case .reply(let reply) = answer.entries[4] else { Issue.record("the fifth is a reply"); return }
        let (text, inReplyTo) = (reply.text, reply.inReplyTo)
        #expect(text == "The sign-in page is in review (app#12).\nI expect it on main this afternoon." && inReplyTo == ["a0b1c2d3e4f5061728394a5b6c7d8e9f"])
        #expect(answer.entries.map(\.at.text) == answer.entries.map(\.at.text).sorted(), "the node's order is kept")
    }

    @Test("new reply fields and a refusal code leave the conversation readable")
    func conversationWithUnreadFields() throws {
        let answer = try JSONDecoder().decode(ConversationAnswer.self, from: Fixtures.sample("conversation.unread"))
        #expect(answer.talkWith == "lead" && !answer.isAwaitingReply)
        #expect(answer.entries.map(\.id) == [
            "a0b1c2d3e4f5061728394a5b6c7d8e9f", "c-0002", "c-0003", "c-0004", "0123456789abcdef0123456789abcdef",
        ])
        let last = try #require(answer.entries.last)
        guard case .message(_, _, let text, let state, let reason) = last else {
            Issue.record("the last entry is a refused message")
            return
        }
        #expect(state == .refused && text == "Send me the link.")
        #expect(reason == "no agent of this team takes messages at that target")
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
        guard case .reply(let reply) = answer.entries[1] else { Issue.record("a reply"); return }
        let replyText = reply.text
        #expect(replyText == "yes?")
    }

    @Test("a reply the agent wrote again after a held one says so; left out, or any value but true, it does not, and the entry and the thread are kept")
    func writtenAgain() throws {
        func replies(_ extra: String) throws -> [Bool] {
            let answer = try conversation(#"""
            {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"entries":[
              {"kind":"reply","id":"c-1","at":"2026-11-29T12:02:00Z","text":"Again.","inReplyTo":[]\#(extra)},
              {"kind":"held","id":"c-2","at":"2026-11-29T12:03:00Z","inReplyTo":[]}
            ]}
            """#)
            #expect(answer.entries.count == 2, "the thread is kept: \(extra)")
            return answer.entries.compactMap { entry in if case .reply(let reply) = entry, reply.text == "Again." { reply.isWrittenAgain } else { nil } }
        }
        #expect(try replies(#","isWrittenAgain":true"#) == [true])
        for extra in ["", #","isWrittenAgain":false"#, #","isWrittenAgain":"yes""#, #","isWrittenAgain":1"#, #","isWrittenAgain":null"#, #","isWrittenAgain":[true]"#] {
            #expect(try replies(extra) == [false], "\(extra)")
        }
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

    @Test("an outcome the app does not know is the unknown outcome, never a success")
    func openOutcome() throws {
        #expect(try JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"teleported"}"#.utf8)).outcome == .unknown)
        #expect(try JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"delivered"}"#.utf8)).outcome == .delivered)
    }
}
