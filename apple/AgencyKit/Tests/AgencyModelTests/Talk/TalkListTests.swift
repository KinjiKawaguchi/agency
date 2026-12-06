@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The list of agents one can talk to, as the web's `agentFilter` works it out: the same cases, so that the two screens narrow the same agents the same way.
@Suite("The list of agents one can talk to")
struct TalkListTests {
    private static func agent(
        _ label: String, _ team: String, org: String = "acme", state: String? = nil, isAwaitingReply: Bool = false, last: (kind: String, at: String)? = nil, unread: String? = nil
    ) throws -> TalkableAgent {
        let stateField = state.map { #","state":"\#($0)""# } ?? ""
        let lastField = last.map { #","last":{"at":"\#($0.at)","kind":"\#($0.kind)"}"# } ?? ""
        let json = #"{"org":"\#(org)","team":"\#(team.lowercased())","teamLabel":"\#(team)","talkWith":"\#(label.lowercased())","label":"\#(label)","isAwaitingReply":\#(isAwaitingReply)\#(stateField)\#(lastField)\#(unread.map { #","unread":\#($0)"# } ?? "")}"#
        return try JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    private static func agents() throws -> [TalkableAgent] {
        [try agent("Lead", "App"), try agent("SWE 1", "App", isAwaitingReply: true), try agent("Designer", "Web"), try agent("リード", "ウェブ")]
    }

    private static func names(_ list: [TalkableAgent]) -> [String] { list.map(\.label) }

    @Test("every agent is left, in their order, when nothing is typed or chosen")
    func nothingNarrows() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: .none)) == ["Lead", "SWE 1", "Designer", "リード"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "   "))) == ["Lead", "SWE 1", "Designer", "リード"])
    }

    @Test("a name or the name of the team matches, in any case")
    func matchesNameOrTeam() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "sw"))) == ["SWE 1"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "WEB"))) == ["Designer"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "app"))) == ["Lead", "SWE 1"])
    }

    @Test("every word typed must be in the name and the team, wherever they are")
    func everyWord() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "lead app"))) == ["Lead"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "app designer"))).isEmpty)
    }

    @Test("a full-width letter or space is read as the half-width one, and Japanese names are found")
    func width() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "ＬＥＡＤ　ＡＰＰ"))) == ["Lead"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "リード"))) == ["リード"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "ウェブ"))) == ["リード"])
    }

    @Test("only the chosen teams are kept, and both a team and a word must hold")
    func chosenTeams() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(teams: ["acme/web"]))) == ["Designer"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "swe", teams: ["acme/app", "acme/web"]))) == ["SWE 1"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "designer", teams: ["acme/app"]))).isEmpty)
    }

    @Test("a chosen team that no agent of the list is in narrows nothing, and the others that are still do")
    func goneTeam() throws {
        let all = try Self.agents()
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(teams: ["acme/gone"]))) == ["Lead", "SWE 1", "Designer", "リード"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(teams: ["acme/gone", "acme/web"]))) == ["Designer"])
        #expect(Self.names(TalkList.filtered(all, by: TalkListFilter(query: "lead", teams: ["acme/gone"]))) == ["Lead"])
    }

    @Test("a team of one org is told from the team of another org by its key")
    func orgsApart() throws {
        let two = [try Self.agent("Lead", "App"), try Self.agent("Lead", "App", org: "other")]
        #expect(TalkList.filtered(two, by: TalkListFilter(teams: ["other/app"])).count == 1)
        #expect(TalkList.teamKey(of: two[1]) == "other/app")
    }

    @Test("the teams are listed once each, in the order the agents first show them, and a label two teams share names its org")
    func choices() throws {
        let all = try Self.agents()
        #expect(TalkList.teamChoices(all).map { [$0.key, $0.label] } == [["acme/app", "App"], ["acme/web", "Web"], ["acme/ウェブ", "ウェブ"]])
        let shared = [try Self.agent("Lead", "App"), try Self.agent("Lead", "App", org: "other"), try Self.agent("Designer", "Web")]
        #expect(TalkList.teamChoices(shared).map(\.label) == ["App (acme)", "App (other)", "Web"])
    }

    @Test("the agents and the conversations that wait for a reply are counted from the agents the node listed")
    func counts() throws {
        let all = try Self.agents()
        #expect(TalkList.counts(all) == (4, 1))
        #expect(TalkList.counts([]) == (0, 0))
    }

    @Test("the node's count of replies not read is a whole number from 0, and anything else is no count, never 0")
    func unreadIsTheNodes() throws {
        #expect(try Self.agent("Lead", "App", unread: "2").unread == 2)
        #expect(try Self.agent("Lead", "App", unread: "0").unread == 0)
        #expect(try Self.agent("Lead", "App").unread == nil, "a node that keeps no marks says nothing, which is not 0")
        for odd in ["-1", "1.5", #""2""#, "null", "true", "[]"] {
            #expect(try Self.agent("Lead", "App", unread: odd).unread == nil, "\(odd)")
        }
    }

    @Test("the head totals the replies not read over the whole list, only when every agent has a count and every team was read")
    func totalUnread() throws {
        let counted = [try Self.agent("Lead", "App", unread: "2"), try Self.agent("SWE 1", "App", unread: "1"), try Self.agent("Designer", "Web", unread: "0")]
        #expect(TalkList.totalUnread(counted, unavailable: []) == 3)
        // The list a search or a chosen team leaves does not change it: the total is asked of the whole list.
        #expect(TalkList.filtered(counted, by: TalkListFilter(query: "lead")).count == 1 && TalkList.totalUnread(counted, unavailable: []) == 3)
        // The largest counts a node can say add up without a trap.
        let largest = try (1...3).map { try Self.agent("Agent \($0)", "App", unread: "9007199254740991") }
        #expect(TalkList.totalUnread(largest, unavailable: []) == 3 * 9_007_199_254_740_991)
        // One agent without a count: a partial sum is a floor, not the total.
        let oneMissing = [try Self.agent("Lead", "App", unread: "2"), try Self.agent("SWE 1", "App")]
        #expect(TalkList.totalUnread(oneMissing, unavailable: []) == nil)
        // A team that could not be read: what is counted is a floor.
        #expect(TalkList.totalUnread(counted, unavailable: [UnreadTeam(org: "acme", team: "ios")]) == nil)
        #expect(TalkList.totalUnread(try Self.agents(), unavailable: []) == nil, "a node that gave none")
        #expect(TalkList.totalUnread([], unavailable: []) == nil)
        #expect(TalkList.totalUnread([try Self.agent("Lead", "App", unread: "0")], unavailable: []) == 0, "0 is a number; the head draws nothing for it")
    }

    @Test("a row says the name, the team, the state the team gives, a reply awaited and when it last moved, and a screen reader says all of it")
    func rowWords() throws {
        let now = Date(timeIntervalSince1970: 1_795_521_600)
        let moved = Instant.text(of: now.addingTimeInterval(-5 * 60))
        let working = try Self.agent("Lead", "App", state: "working", isAwaitingReply: true, last: ("reply", moved))
        let row = TalkRowWords(of: working, now: now)
        #expect(row.name == "Lead" && row.team == "チーム App" && row.state == "作業中" && row.isAwaitingReply && row.last == "5 分前に返信" && row.presence == .working)
        #expect(row.spoken == "Lead、チーム App、作業中、返信待ち、5 分前に返信")
        let quiet = TalkRowWords(of: try Self.agent("Swe", "App", last: ("message", moved)), now: now)
        #expect(quiet.state == nil && quiet.presence == nil && quiet.last == "5 分前に送信", "a state the node did not give is not said, and is never idle")
        #expect(quiet.spoken == "Swe、チーム App、5 分前に送信")
        let none = TalkRowWords(of: try Self.agent("Qa", "App", state: "away"), now: now)
        #expect(none.last == Ja.Talk.noConversation && none.state == "起動していません" && none.presence == .away)
        let unknownKind = TalkRowWords(of: try Self.agent("Ux", "App", last: ("pigeon", moved)), now: now)
        #expect(unknownKind.last == "5 分前", "a kind this app does not know says the time alone")
    }
}

private extension Instant {
    /// An instant as the node writes it, for a date.
    static func text(of date: Date) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime]
        return formatter.string(from: date)
    }
}
