import AgencyAPI
import Foundation

/// What a team's budget read gave for the unit's spend: the answer, or that it could not be had.
public struct TeamReading: Equatable, Sendable {
    public let unit: String
    public let answer: BudgetStatus?

    public init(unit: String, answer: BudgetStatus?) {
        self.unit = unit
        self.answer = answer
    }
}

/// The spend of a unit as the teams' budget reads give it (`web/src/pages/org-chart/ui/tabs/budget/budgetModel.ts`): the teams of the unit and of every unit below it, each asked for its own week's
/// spend. A team whose usage could not be read has a spend that is not known, never a 0, and the amounts of different weeks are never added.
public struct UnitSpend: Equatable, Sendable {
    /// The sum of the spend of the teams that were read whole; `nil` when none was, or when the weeks differ.
    public let amount: Double?
    public let weekStart: String?
    /// The units whose teams were not read, or were read in part: named, never counted as none.
    public let unread: [String]
    /// The units whose teams answered for another week than the one most teams answered for, and every team that answered when no week has more teams than another; none of
    /// them is added. `nil` when all the weeks agree.
    public let differentWeeks: [String]?

    public init(amount: Double?, weekStart: String?, unread: [String], differentWeeks: [String]?) {
        self.amount = amount
        self.weekStart = weekStart
        self.unread = unread
        self.differentWeeks = differentWeeks
    }

    /// The week most of the weeks are, which the others differ from; `nil` when two weeks have as many teams, as no week is then the rest's.
    private static func sharedWeek(of weeks: [String]) -> String? {
        let counts = Dictionary(weeks.map { ($0, 1) }, uniquingKeysWith: +)
        let most = counts.values.max() ?? 0
        let leaders = counts.filter { $0.value == most }.keys
        return leaders.count == 1 ? leaders.first : nil
    }

    public static func of(_ readings: [TeamReading]) -> UnitSpend {
        let known = readings.filter { $0.answer.map { !$0.team.isPartial } ?? false }
        let unread = readings.filter { $0.answer == nil || $0.answer?.team.isPartial == true }.map(\.unit)
        let weeks = known.compactMap { $0.answer?.weekStart }
        if Set(weeks).count > 1 {
            // With no shared week every answer's week differs from it, so every team that answered is named.
            let shared = sharedWeek(of: weeks)
            let others = known.filter { $0.answer?.weekStart != shared }.map(\.unit)
            return UnitSpend(amount: nil, weekStart: nil, unread: unread, differentWeeks: others)
        }
        guard let first = known.first?.answer else { return UnitSpend(amount: nil, weekStart: nil, unread: unread, differentWeeks: nil) }
        var total = 0.0
        for reading in known { if let answer = reading.answer { total += answer.team.spentUsd } }
        return UnitSpend(amount: total, weekStart: first.weekStart, unread: unread, differentWeeks: nil)
    }

    /// One line of the breakdown: the unit itself, or one of the units directly below it.
    public struct Row: Equatable, Sendable, Identifiable {
        public let unit: String
        public let label: String
        public let isSelf: Bool
        public let spend: UnitSpend
        public var id: String { isSelf ? "\(unit)/self" : unit }
    }

    /// Where the unit's spend went: the unit's own team (when it spent anything) and each unit directly below it, with the spend of the teams under it. A unit with none below has none.
    public static func breakdown(of unit: String, in tree: UnitTree, readings: [TeamReading]) -> [Row] {
        let children = tree.childrenOf(unit)
        guard !children.isEmpty, let current = tree.units[unit] else { return [] }
        let own = UnitSpend.of(readings.filter { $0.unit == unit })
        var rows: [Row] = []
        // Only a unit with a team has a reading, so a unit without one has no amount and no line.
        if let amount = own.amount, amount > 0 { rows.append(Row(unit: unit, label: current.label, isSelf: true, spend: own)) }
        for child in children {
            let ids = Set(UnitTasksScope.teams(of: child, in: tree))
            rows.append(Row(unit: child, label: tree.units[child]?.label ?? child, isSelf: false, spend: UnitSpend.of(readings.filter { ids.contains($0.unit) })))
        }
        return rows
    }
}

/// Whether a unit's 予算 tab is offered (the web's `useBudgetAccess`): one part that can be read keeps it, a part still awaited holds its place, and a part whose read failed keeps it with
/// the failure. It is not offered when every part has nothing to tell.
public enum UnitBudgetTabAccess {
    public static func of(weekly: TabAccess, spend: TabAccess, funding: TabAccess) -> TabAccess {
        let parts = [weekly, spend, funding]
        for answer in [TabAccess.available, .loading, .unknown] where parts.contains(answer) { return answer }
        return .none
    }
}
