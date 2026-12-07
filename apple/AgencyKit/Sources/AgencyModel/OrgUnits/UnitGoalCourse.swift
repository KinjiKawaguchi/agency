import AgencyAPI
import Foundation

extension UnitGoals {
    /// The owner's numbers beside the goals: the latest number of each KPI and its course over 90 days. A target is every reader's; the numbers are the owner's alone, so a viewer the
    /// node refuses them to sees none of this part and is told nothing of it.
    public enum Course: Equatable, Sendable {
        /// The numbers are being read: bars where they will be.
        case loading
        /// Not the viewer's: nothing is drawn and nothing is said.
        case none
        /// They could not be read: said once, above the goals, and the targets stay.
        case failed
        case ready([String: UnitResults.Row])

        /// The numbers of the KPI `id`; `nil` when the owner's numbers have no row for it.
        public func row(of id: String) -> UnitResults.Row? {
            if case .ready(let rows) = self { rows[id] } else { nil }
        }
    }

    /// What the owner's read of the org says, as the goal tab needs it.
    public static func course(access: TabAccess, body: UnitResults.Body) -> Course {
        if access == .none { return .none }
        switch body {
        case .loading: return .loading
        case .empty: return .ready([:])
        case .failed, .signInEnded: return .failed
        case .kpis(let rows): return .ready(Dictionary(rows.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }))
        }
    }
}

extension OutcomesStore {
    /// The numbers beside the goals of `org`.
    public func goalCourse(of org: String) -> UnitGoals.Course {
        UnitGoals.course(access: resultsAccess(of: org), body: unitResults(of: org))
    }
}

/// What entering a number of a KPI needs and a KPI's history shows, from the owner's numbers of the org.
public struct GoalNumbers: Equatable, Sendable {
    public let kpi: Kpi
    /// The node's today, which the day of a new number starts at.
    public let today: String
    /// The history of the KPI when the owner has opened it; `nil` while it is closed.
    public let history: HistoryState?
}

extension OutcomesStore {
    /// The owner's numbers of the KPI `kpi` in `org`; `nil` when they have none for it (they are not the viewer's, were not read, or the KPI is not among them), so nothing of entering a
    /// number or reading its history is offered then.
    public func goalNumbers(of kpi: String, in org: String) -> GoalNumbers? {
        guard let one = orgs.first(where: { $0.id == org }), let card = one.cards.first(where: { $0.id == kpi }) else { return nil }
        return GoalNumbers(kpi: card.kpi, today: one.until, history: histories[Self.historyKey(org: org, kpi: kpi)])
    }
}
