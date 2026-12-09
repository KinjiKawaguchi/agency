@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What the section of a member's recent activity says (`RecentActivity` and `Recent` of the web's `PersonPage.tsx`, `useHeldRefs.ts`), and the line each event is told in (`Line` of `FlowFeed.tsx`).
@Suite("The section of a member's recent activity")
struct MemberRecentSectionTests {
    private let now = ISO8601DateFormatter().date(from: "2026-11-24T12:00:00Z")!
    private let app = UnitTeam(org: "acme", team: "app", label: "App")
    private let docs = UnitTeam(org: "acme", team: "docs", label: "Docs")

    private func page(_ kind: ChartMember.Kind = .agent, hasReading: Bool = true) -> MemberPage {
        MemberPage(
            member: ChartMember(id: "lead", label: "Lead", kind: kind, unit: "app", team: "app"), head: nil, note: "", awaited: [], isStateAwaited: false,
            hasReading: hasReading, names: ["acme/app": "lead-rt"]
        )
    }

    private func instant(minutesAgo: Int) -> Instant {
        let date = now.addingTimeInterval(TimeInterval(-minutesAgo * 60))
        return try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: date))\"".utf8))
    }

    private func said(_ id: String, team: String = "app") -> TaggedActivity {
        TaggedActivity(org: "acme", team: team, event: ActivityEvent(id: id, at: instant(minutesAgo: 5), kind: .message(from: "lead-rt", to: "dev", summary: "hello")))
    }

    private func stream(_ events: [TaggedActivity] = [], failing: [String] = [], unreported: [String] = [], pending: [String] = []) -> MemberRecent.Stream {
        MemberRecent.Stream(events: events, failing: failing, unreported: unreported, pending: pending)
    }

    private let settled = MemberRecent.Held(refs: [], isReading: false)

    private func section(
        _ page: MemberPage, teams: [UnitTeam]? = nil, _ stream: MemberRecent.Stream, held: MemberRecent.Held? = nil
    ) -> MemberRecent.Section {
        MemberRecent.section(of: page, teams: teams ?? [app], stream: stream, held: held ?? settled, now: now)
    }

    @Test("an agent has the section always, and a person only when a team says something of them")
    func whoHasIt() {
        #expect(section(page(.person, hasReading: false), stream()) == .hidden)
        #expect(section(page(.person, hasReading: true), stream()) == .known(rows: [], unread: [], isEmpty: true))
        #expect(section(page(.agent, hasReading: false), stream()) == .known(rows: [], unread: [], isEmpty: true))
        #expect(section(page(.agent, hasReading: true), stream()) == .known(rows: [], unread: [], isEmpty: true))
    }

    @Test("no team to read says so, before anything else")
    func noTeam() {
        #expect(section(page(), teams: [], stream(pending: ["acme/app"])) == .noTeam)
    }

    @Test("while a team has not been read, or the tickets are being asked, an empty list is a wait, not 'nothing happened'")
    func awaited() {
        #expect(section(page(), stream(pending: ["acme/app"])) == .awaited)
        #expect(section(page(), stream(), held: MemberRecent.Held(refs: [], isReading: true)) == .awaited)
    }

    @Test("what is already known is shown while the rest is read")
    func shownWhileRead() {
        guard case .known(let rows, _, _) = section(page(), stream([said("m1")], pending: ["acme/docs"]), held: MemberRecent.Held(refs: [], isReading: true)) else {
            Issue.record("the events that are known are shown")
            return
        }
        #expect(rows.map(\.id) == ["acme/app/m1"])
    }

    @Test("an empty list says that nothing moved only when every team was read and reports activity")
    func emptiness() {
        #expect(section(page(), stream()) == .known(rows: [], unread: [], isEmpty: true))
        #expect(section(page(), stream(failing: ["acme/app"])) == .known(rows: [], unread: ["App"], isEmpty: false))
        #expect(section(page(), stream(unreported: ["acme/app"])) == .known(rows: [], unread: [], isEmpty: false))
    }

    @Test("a team that could not be read is named by its label, or by its key when the page does not know it, with the events that were read")
    func unreadNamed() {
        guard case .known(let rows, let unread, let isEmpty) = section(page(), stream([said("m1")], failing: ["acme/docs", "acme/app"])) else {
            Issue.record("the events are shown")
            return
        }
        #expect(unread == ["acme/docs", "App"] && !isEmpty && rows.count == 1)
    }

    @Test("a row names its team only when the page reads several, and has the time and the line of its event")
    func rows() {
        guard case .known(let alone, _, _) = section(page(), stream([said("m1")])), case .known(let several, _, _) = section(page(), teams: [app, docs], stream([said("m1")])) else {
            Issue.record("the events are shown")
            return
        }
        #expect(alone.map(\.team) == [nil] && several.map(\.team) == ["App"])
        #expect(several.first?.at == now.addingTimeInterval(-300))
        #expect(several.first?.line == MemberRecent.Line(words: "lead-rt → dev", text: "hello", isSummary: true))
    }

    @Test("the tickets are asked for only when the owner may read them and a team names the member; a read that failed is not waited for")
    func heldReading() {
        typealias Held = MemberRecent.Held
        let names = ["acme/app": "lead-rt"]
        #expect(Held.of(access: .loading, names: names, answer: nil, hasFailed: false) == Held(refs: [], isReading: true))
        #expect(Held.of(access: .available, names: names, answer: nil, hasFailed: false) == Held(refs: [], isReading: true))
        #expect(Held.of(access: .available, names: names, answer: nil, hasFailed: true) == Held(refs: [], isReading: false))
        #expect(Held.of(access: .available, names: [:], answer: nil, hasFailed: false) == Held(refs: [], isReading: false))
        #expect(Held.of(access: .none, names: names, answer: nil, hasFailed: false) == Held(refs: [], isReading: false))
        #expect(Held.of(access: .unknown, names: names, answer: nil, hasFailed: false) == Held(refs: [], isReading: false))
    }

    @Test("the line of each kind of event is told in the web's words")
    func lines() {
        func line(_ kind: ActivityEvent.Kind) -> MemberRecent.Line { MemberRecent.line(of: ActivityEvent(id: "e", at: instant(minutesAgo: 1), kind: kind)) }
        #expect(line(.message(from: "a", to: "b", summary: "")) == MemberRecent.Line(words: "a → b", text: "にメッセージ", isSummary: false))
        #expect(line(.statusChanged(ref: "R-1", title: "T", from: .next, to: .inProgress, epic: nil)) == MemberRecent.Line(words: "R-1 が 次にやる → 作業中", text: "T", isSummary: true))
        #expect(line(.itemAdded(ref: "R-1", title: "T", assignee: nil, epic: nil)) == MemberRecent.Line(words: "R-1 を足しました", text: "T", isSummary: true))
        #expect(line(.itemAdded(ref: "R-1", title: "T", assignee: "bob", epic: nil)) == MemberRecent.Line(words: "R-1 を足しました（担当 bob）", text: "T", isSummary: true))
        #expect(line(.prOpened(ref: "R-1", title: "T", by: nil, issue: nil, epic: nil)) == MemberRecent.Line(words: "R-1 を出しました", text: "T", isSummary: true))
        #expect(line(.prMerged(ref: "R-1", title: "T", by: nil, issue: nil, epic: nil, leadSeconds: nil)) == MemberRecent.Line(words: "R-1 をマージしました", text: "T", isSummary: true))
    }

    // MARK: from the store to the section

    private struct Source: ActivitySource {
        let events: [ActivityEvent]
        func activity(org: String, team: String, since: Date, limit: Int?) async throws -> Activity {
            Activity(org: org, team: team, generatedAt: events.last?.at ?? events[0].at, events: events)
        }
    }

    private var tree: UnitTree {
        UnitTree(units: [ChartUnit(id: "app", label: "App", team: ChartTeam(node: "https://node.example"), holds: ChartHolds(people: 0, agents: 0))])
    }

    @MainActor
    @Test("the section is made of what the store holds for the teams the page reads, and is none without a store or a page")
    func fromTheStore() async {
        let reference = Date()
        let at = try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: reference.addingTimeInterval(-60)))\"".utf8))
        let store = ActivityStreamStore(source: Source(events: [ActivityEvent(id: "m1", at: at, kind: .message(from: "lead-rt", to: "dev", summary: "hello"))]))
        let before = MemberRecent.section(of: page(), org: "acme", tree: tree, activity: store, access: .none, answer: nil, hasFailed: false, now: reference)
        #expect(before == .awaited, "the team the page reads has not been read")
        await store.refresh(teams: MemberRecent.teams(of: page(), org: "acme", tree: tree).map { StreamTeam(org: $0.org, team: $0.team) })
        guard case .known(let rows, _, let isEmpty) = MemberRecent.section(of: page(), org: "acme", tree: tree, activity: store, access: .none, answer: nil, hasFailed: false, now: reference) else {
            Issue.record("the event the team gave is shown")
            return
        }
        #expect(rows.map(\.id) == ["acme/app/m1"] && !isEmpty)
        #expect(MemberRecent.section(of: page(), org: "acme", tree: tree, activity: nil, access: .none, answer: nil, hasFailed: false, now: reference) == .hidden)
        #expect(MemberRecent.section(of: nil, org: "acme", tree: tree, activity: store, access: .none, answer: nil, hasFailed: false, now: reference) == .hidden)
    }

    private struct Hanging: ActivitySource {
        func activity(org: String, team: String, since: Date, limit: Int?) async throws -> Activity {
            try await Task.sleep(for: .seconds(1_000))
            throw CancellationError()
        }
    }

    @MainActor
    @Test("while the first read of a followed team has not answered the section waits")
    func waitsForTheFirstRead() async {
        let store = ActivityStreamStore(source: Hanging())
        let teams = MemberRecent.teams(of: page(), org: "acme", tree: tree).map { StreamTeam(org: $0.org, team: $0.team) }
        let reading = Task { await store.refresh(teams: teams) }
        for _ in 0..<2_000 where store.pending.isEmpty { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(store.followed == ["acme/app"] && store.pending == ["acme/app"])
        #expect(MemberRecent.section(of: page(), org: "acme", tree: tree, activity: store, access: .none, answer: nil, hasFailed: false, now: Date()) == .awaited)
        reading.cancel()
        await reading.value
    }
}
