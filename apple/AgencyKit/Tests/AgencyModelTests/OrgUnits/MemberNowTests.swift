@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What the owner's page says of what waits for their answer, and why a member has no state (`web/src/pages/org-chart/ui/person/waiting.ts`, `PersonPage.tsx`).
@MainActor
@Suite("What a member is doing now")
struct MemberNowTests {
    private func ref(_ id: String, _ label: String) -> TeamRef {
        try! JSONDecoder().decode(TeamRef.self, from: Data(#"{"id":"\#(id)","label":"\#(label)","location":"local"}"#.utf8))
    }

    private func team(_ id: String, label: String? = nil, mine: [String]) -> TeamReadState {
        let requests = mine.map {
            #"{"id":"\#($0)","kind":"question","title":"T","context":"","from":"lead","createdAt":"2026-12-02T11:00:00Z","blocks":[],"options":[],"answerWith":{"kind":"answer","target":"\#($0)"}}"#
        }
        let others = #"{"id":"someone-elses","kind":"question","title":"T","context":"","from":"lead","to":"bob","createdAt":"2026-12-02T11:00:00Z","blocks":[],"options":[],"answerWith":{"kind":"answer","target":"someone-elses"}}"#
        let json = #"{"view":{"org":"acme","team":"\#(id)","label":"\#(label ?? id)","generatedAt":"2026-12-02T12:00:00Z","people":[],"requests":[\#((requests + [others]).joined(separator: ","))],"work":[],"epics":[]},"viewer":"owner","mine":[\#(mine.map { "\"\($0)\"" }.joined(separator: ","))],"waitingOnViewer":[],"source":{"kind":"local"}}"#
        return TeamReadState(team: ref(id, id), read: .ready(try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))))
    }

    private func state(_ id: String, _ read: TeamReadState.Read) -> TeamReadState { TeamReadState(team: ref(id, id.capitalized), read: read) }

    @Test("the requests that wait are counted by team from the requests the node lists as the viewer's, and only teams that hold any are named")
    func counted() {
        let waiting = WaitingOnYou.of([team("app", label: "App", mine: ["r-1", "r-2"]), team("docs", mine: []), team("site", label: "Site", mine: ["r-3"])])
        #expect(waiting == .known(perTeam: [.init(team: "App", count: 2), .init(team: "Site", count: 1)], unread: []))
        #expect(waiting.total == 3)
    }

    @Test("a team that has not answered yet makes it loading, and one that could not be read is named, never counted as none")
    func loadingAndUnread() {
        #expect(WaitingOnYou.of([team("app", mine: ["r-1"]), state("docs", .loading)]) == .loading)
        let partial = WaitingOnYou.of([team("app", label: "App", mine: ["r-1"]), state("docs", .failed)])
        #expect(partial == .known(perTeam: [.init(team: "App", count: 1)], unread: ["Docs"]))
        #expect(WaitingOnYou.of([state("docs", .failed)]) == .known(perTeam: [], unread: ["Docs"]))
        #expect(WaitingOnYou.of([]) == .known(perTeam: [], unread: []), "an org with no teams has nothing waiting")
    }

    @Test("the sentences are the web's: none, some with the teams, the part that was read with the ones that were not, or only the ones that were not")
    func sentences() {
        typealias W = Ja.UnitPerson.Now.Waiting
        #expect(W.sentences(.known(perTeam: [], unread: [])) == [W.none])
        #expect(W.sentences(.known(perTeam: [.init(team: "App", count: 2)], unread: [])) == [W.some(2, ["App 2 件"])])
        #expect(W.sentences(.known(perTeam: [.init(team: "App", count: 2)], unread: ["Docs"])) == [W.partial(["App 2 件"]), W.teamsUnread(["Docs"])])
        #expect(W.sentences(.known(perTeam: [], unread: ["Docs"])) == [W.teamsUnread(["Docs"])])
        #expect(W.sentences(.loading).isEmpty)
    }

    // MARK: Why a member has no state

    private let agent = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "app", team: "app")
    private let person = ChartMember(id: "bob", label: "Bob", kind: .person, unit: "app")

    private func page(_ member: ChartMember, hasReading: Bool = false, isAwaited: Bool = false) -> MemberPage {
        MemberPage(member: member, head: nil, note: "", awaited: [], isStateAwaited: isAwaited, hasReading: hasReading)
    }

    private func chart(viewer: String? = nil) -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, viewer: viewer, units: [], members: [])
    }

    @Test("an agent no view names says the team does not say; a person says the runtime gives it only when it returns one; a member whose team failed says it could not be read")
    func unknown() {
        #expect(MemberNow.of(page(agent), in: chart(), reads: [team("app", mine: [])]).unknown == .unreadable)
        #expect(MemberNow.of(page(person), in: chart(), reads: []).unknown == .human)
        #expect(MemberNow.of(page(agent), in: chart(), reads: [state("app", .failed)]).unknown == .teamFailed)
        #expect(MemberNow.of(page(agent), in: chart(), reads: [state("docs", .failed)]).unknown == .unreadable, "another team that failed says nothing of this one")
    }

    @Test("nothing is said while the state is still being read, nor when a view gave one")
    func notWhileRead() {
        #expect(MemberNow.of(page(agent, isAwaited: true), in: chart(), reads: [state("app", .loading)]).unknown == nil)
        #expect(MemberNow.of(page(agent, hasReading: true), in: chart(), reads: []).unknown == nil)
    }

    @Test("only the viewer's own page says what waits for their answer")
    func onlyTheViewer() {
        #expect(MemberNow.of(page(person), in: chart(viewer: "bob"), reads: [team("app", mine: ["r-1"])]).waiting == .known(perTeam: [.init(team: "app", count: 1)], unread: []))
        #expect(MemberNow.of(page(person), in: chart(viewer: "alice"), reads: [team("app", mine: ["r-1"])]).waiting == nil)
        #expect(MemberNow.of(page(person), in: chart(), reads: []).waiting == nil, "a node that does not say who the reader is marks no one")
    }

    // MARK: The store

    private final class Source: OrgChartSource, @unchecked Sendable {
        let failing: Set<String>
        init(failing: Set<String>) { self.failing = failing }
        func about() async throws -> About { About(capabilities: ["orgChart"]) }
        func orgChart(org: String) async throws -> OrgChartAnswer { OrgChartAnswer(org: org, label: "Acme", version: 1, units: [], members: []) }
        func orgDefinition(org: String) async throws -> OrgDefinition { OrgDefinition(org: org, label: "Acme", departments: [], people: [], teams: []) }
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"""
            {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"},{"id":"docs","label":"Docs","location":"local","viewer":"owner"}]}]}
            """#.utf8))
        }
        func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
            if failing.contains(team) { throw NodeError.http(status: 500, message: nil) }
            return TeamSnapshots.snapshot(org: org, team: team, people: [TeamSnapshots.person("a", "working")])
        }
    }

    @Test("the store says for each team of the org whether its view is held, or its first read ended in a failure with none held, or it is still read")
    func storeReads() async {
        let store = OrgChartStore(source: Source(failing: ["docs"]), retry: .never)
        #expect(store.teamReads(of: "acme").isEmpty, "before the account is read there are no teams")
        await store.refresh()
        let reads = store.teamReads(of: "acme")
        #expect(reads.map(\.team.id) == ["app", "docs"])
        if case .ready(let snapshot) = reads[0].read { #expect(snapshot.view.team == "app") } else { Issue.record("app should be ready") }
        #expect(reads[1].read == .failed)
        #expect(store.teamReads(of: "other").isEmpty)
    }
}
