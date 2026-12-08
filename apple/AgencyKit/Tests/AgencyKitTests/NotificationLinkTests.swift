import Foundation
import Testing
@testable import AgencyKit

@Suite("NotificationLink")
struct NotificationLinkTests {
    private func payload(_ keys: [String: Any]) -> [AnyHashable: Any] { ["aps": ["alert": "x"], "agency": keys] }

    @Test("a payload without a type is a request")
    func request() throws {
        let link = NotificationLink(userInfo: payload(["org": "acme", "team": "app", "request": "r-1"]))
        #expect(link == .request(try #require(RequestLink(userInfo: payload(["org": "acme", "team": "app", "request": "r-1"])))))
    }

    @Test("a device payload opens the devices screen")
    func device() {
        #expect(NotificationLink(userInfo: payload(["type": "device"])) == .devices)
    }

    @Test("a decision payload names the org, the team and the decision")
    func decision() {
        #expect(NotificationLink(userInfo: payload(["type": "decision", "org": "acme", "team": "app", "id": "dc-1"])) == .decision(org: "acme", team: "app", id: "dc-1"))
    }

    @Test("a reply payload names the conversation by the org, the team and the agent's route key, and nothing else of it")
    func reply() {
        let keys: [String: Any] = ["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]
        #expect(NotificationLink(userInfo: payload(keys)) == .reply(org: "acme", team: "app", talkWith: "reviewer"))
        #expect(NotificationLink.reply(org: "acme", team: "app", talkWith: "reviewer").org == "acme")
        // The reply's words are never in a push; if one carried some, they are not read.
        var withText = keys
        withText["text"] = "the answer"
        withText["body"] = "the answer"
        #expect(NotificationLink(userInfo: payload(withText)) == .reply(org: "acme", team: "app", talkWith: "reviewer"))
    }

    @Test("a reply that does not name its conversation by identifiers this app takes opens the list of conversations, and no other screen", arguments: [
        ["type": "reply"], ["type": "reply", "org": "acme", "team": "app"], ["type": "reply", "org": "acme", "talkWith": "reviewer"],
        ["type": "reply", "org": "a b", "team": "app", "talkWith": "reviewer"], ["type": "reply", "org": "acme", "team": "app", "talkWith": "../x"],
        ["type": "reply", "org": "acme", "team": "app", "talkWith": String(repeating: "a", count: 201)],
    ])
    func replyWithoutAConversation(keys: [String: String]) {
        #expect(NotificationLink(userInfo: payload(keys)) == .replies)
        #expect(NotificationLink.replies.org == nil)
    }

    @Test("a recovery payload names the org, and a missing or odd one gives no link")
    func recovery() {
        #expect(NotificationLink(userInfo: payload(["type": "recovery", "org": "acme"])) == .recovery(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "recovery"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": "recovery", "org": "a b"])) == nil)
    }

    @Test("an agent's change of a unit names the org, and a missing or odd one gives no link; the unit, the agent and the removal are not read")
    func unit() {
        let keys: [String: Any] = ["type": "unit", "org": "acme", "unit": "dev", "agent": "scout", "isRemoval": false]
        #expect(NotificationLink(userInfo: payload(keys)) == .unit(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "unit", "org": "acme", "isRemoval": true])) == .unit(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "unit"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": "unit", "org": "a b"])) == nil)
        #expect(NotificationTap(userInfo: ["agency": keys])?.org == "acme")
    }

    @Test("a broken rule names the org and the unit, and a missing or odd one gives no link; the plugin, the node and every other key are not read")
    func rule() {
        let keys: [String: Any] = ["type": "rule", "org": "acme", "unit": "dev", "plugin": "spend", "node": "n1"]
        #expect(NotificationLink(userInfo: payload(keys)) == .rule(org: "acme", unit: "dev"))
        #expect(NotificationLink(userInfo: payload(keys.merging(["rule": "r-1", "limit": 9, "value": 12, "plugin": "a b"]) { $1 })) == .rule(org: "acme", unit: "dev"))
        #expect(NotificationLink.rule(org: "acme", unit: "dev").org == "acme")
        #expect(NotificationTap(userInfo: ["agency": keys])?.org == "acme")
        for odd: [String: Any] in [["org": "acme"], ["unit": "dev"], ["org": "acme", "unit": ""], ["org": "acme", "unit": "a/b"], ["org": "acme", "unit": 7],
                                   ["org": "a b", "unit": "dev"], ["org": "", "unit": "dev"], ["org": "acme", "unit": "dev x"]] {
            #expect(NotificationLink(userInfo: payload(odd.merging(["type": "rule"]) { $1 })) == nil, Comment(rawValue: "\(odd)"))
        }
    }

    @Test("a team's node payload names the org, and a missing or odd one gives no link; the team and the count are not read")
    func teamNode() {
        let keys: [String: Any] = ["type": "teamNode", "org": "acme", "team": "app", "teams": 3, "state": "gone"]
        #expect(NotificationLink(userInfo: payload(keys)) == .teamNode(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "teamNode", "org": "acme", "state": "back"])) == .teamNode(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "teamNode"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": "teamNode", "org": "a b"])) == nil)
        #expect(NotificationTap(userInfo: ["agency": keys])?.org == "acme")
    }

    @Test("a root payload names the org, and a missing or odd one gives no link")
    func root() {
        #expect(NotificationLink(userInfo: payload(["type": "root", "org": "acme", "id": "h-1"])) == .root(org: "acme"))
        #expect(NotificationLink(userInfo: payload(["type": "root", "id": "h-1"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": "root", "org": "a b"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": "root", "org": "acme"]))?.org == "acme")
    }

    @Test("a decision payload with a missing or odd value gives no link", arguments: [
        ["type": "decision", "team": "app", "id": "dc-1"],
        ["type": "decision", "org": "acme", "id": "dc-1"],
        ["type": "decision", "org": "acme", "team": "app"],
        ["type": "decision", "org": "ac me", "team": "app", "id": "dc-1"],
        ["type": "decision", "org": "acme", "team": "app", "id": "dc-1/../x"],
        ["type": "decision", "org": "acme", "team": "app", "id": ""],
    ] as [[String: String]])
    func badDecision(keys: [String: String]) {
        #expect(NotificationLink(userInfo: payload(keys)) == nil)
    }

    @Test("a type this app does not know, a type that is not text, and a payload that is not ours give no link")
    func unknown() {
        #expect(NotificationLink(userInfo: payload(["type": "invoice", "org": "acme", "team": "app", "request": "r-1"])) == nil)
        #expect(NotificationLink(userInfo: payload(["type": 7, "org": "acme", "team": "app", "request": "r-1"])) == nil)
        #expect(NotificationLink(userInfo: ["aps": ["alert": "x"]]) == nil)
        #expect(NotificationLink(userInfo: payload(["org": "acme", "team": "app"])) == nil)
    }
}

@Suite("NotificationTap")
struct NotificationTapTests {
    private let id = "02ae509c6b20999646d3c600687ee1bf"
    private func payload(_ keys: [String: Any]) -> [AnyHashable: Any] { ["aps": ["alert": "x"], "agency": keys] }

    @Test("a push names the node that sent it, for every kind")
    func names() {
        for keys: [String: Any] in [
            ["org": "acme", "team": "app", "request": "r-1", "node": id],
            ["type": "device", "node": id],
            ["type": "decision", "org": "acme", "team": "app", "id": "dc-1", "node": id],
        ] {
            #expect(NotificationTap(userInfo: payload(keys))?.node == id, Comment(rawValue: "\(keys)"))
        }
    }

    @Test("a push with no node, or one that is not an id, names none, and its link is unchanged")
    func none() throws {
        for node: Any? in [nil, "", "work.example.com", "02AE509C6B20999646D3C600687EE1BF", 7, ["a": 1]] {
            var keys: [String: Any] = ["type": "device"]
            if let node { keys["node"] = node }
            let tap = try #require(NotificationTap(userInfo: payload(keys)))
            #expect(tap.node == nil)
            #expect(tap.link == .devices)
        }
    }

    @Test("a tap on a payload this app cannot place opens the inbox, with the node it names, and one it can place opens its link")
    func opening() throws {
        let node = String(repeating: "a1", count: 16)
        let named = payload(["type": "mystery"]).merging(["agency": ["type": "mystery", "node": node]]) { $1 }
        #expect(NotificationTap.opening(userInfo: named).link == .inbox)
        #expect(NotificationTap.opening(userInfo: named).node == node)
        #expect(NotificationTap.opening(userInfo: [:]).link == .inbox)
        #expect(NotificationTap.opening(userInfo: [:]).node == nil)
        #expect(NotificationTap.opening(userInfo: payload(["type": "device"])).link == .devices)
        #expect(NotificationLink.inbox.org == nil)
        // No payload names the inbox: it is only what a payload that names nothing leads to.
        #expect(NotificationLink(userInfo: payload(["type": "inbox"])) == nil)
    }

    @Test("a payload with no link gives no tap, with or without a node")
    func noLink() {
        #expect(NotificationTap(userInfo: payload(["type": "nonsense", "node": id])) == nil)
        #expect(NotificationTap(userInfo: ["aps": ["alert": "x"]]) == nil)
    }
}

@Suite("NotificationTap age and org")
struct NotificationTapAgeTests {
    private let payload: [AnyHashable: Any] = ["agency": ["org": "acme", "team": "app", "request": "r-1"]]

    @Test("a tap is stale after a minute, and not before")
    func stale() throws {
        let start = Date(timeIntervalSince1970: 1_800_000_000)
        let tap = try #require(NotificationTap(userInfo: payload, receivedAt: start))
        #expect(!tap.isStale(now: start))
        #expect(!tap.isStale(now: start.addingTimeInterval(60)))
        #expect(tap.isStale(now: start.addingTimeInterval(60.5)))
    }

    @Test("the org of a tap is the org of its link, and a device request has none")
    func org() throws {
        #expect(NotificationTap(userInfo: payload)?.org == "acme")
        #expect(NotificationTap(userInfo: ["agency": ["type": "decision", "org": "lab", "team": "app", "id": "d-1"]])?.org == "lab")
        #expect(NotificationTap(userInfo: ["agency": ["type": "device"]])?.org == nil)
        #expect(NotificationTap(userInfo: ["agency": ["type": "recovery", "org": "acme"]])?.org == "acme")
    }
}
