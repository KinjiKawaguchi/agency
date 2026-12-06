import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/budget` (`docs/protocol.md`, "Units' budgets"): how this week's spend stands against the budget of every unit, and what each unit has given to the units below
/// it. The node works out the state and the excess; the app draws them, and works out neither. It is read as the web reads it (`web/src/units/tabs/budget/unitBudgetAnswers.ts`): an
/// answer that contradicts itself is a failed read, never a number the app made up.
public struct UnitBudgets: Decodable, Equatable, Sendable {
    public let org: String
    /// The Monday of the node's week, `YYYY-MM-DD`.
    public let weekStart: String
    /// The org's row: every team's spend, and the frame of the org's one top unit when there is one.
    public let total: UnitBudget
    /// One row for each unit, in the order of the definition.
    public let units: [UnitBudget]

    private enum Keys: String, CodingKey { case org, weekStart, total, units }

    public init(org: String, weekStart: String, total: UnitBudget, units: [UnitBudget]) {
        self.org = org
        self.weekStart = weekStart
        self.total = total
        self.units = units
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let week = try container.decode(String.self, forKey: .weekStart)
        guard Self.isDay(week) else {
            throw DecodingError.dataCorruptedError(forKey: .weekStart, in: container, debugDescription: "not a day")
        }
        weekStart = week
        org = try container.decode(String.self, forKey: .org)
        total = try container.decode(UnitBudget.self, forKey: .total)
        units = try container.decode([UnitBudget].self, forKey: .units)
        guard total.unit == nil, total.givenUsd == nil, !total.isExceeded, units.allSatisfy({ $0.unit != nil }) else {
            throw DecodingError.dataCorruptedError(forKey: .units, in: container, debugDescription: "a row has the wrong identity")
        }
        guard Set(units.compactMap(\.unit)).count == units.count else {
            throw DecodingError.dataCorruptedError(forKey: .units, in: container, debugDescription: "a unit twice")
        }
    }

    private static func isDay(_ text: String) -> Bool {
        let parts = text.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
              let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]), (1...12).contains(month), (1...31).contains(day)
        else { return false }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? .current
        let parsed = calendar.date(from: DateComponents(year: year, month: month, day: day))
        return parsed.map { calendar.dateComponents([.year, .month, .day], from: $0) == DateComponents(year: year, month: month, day: day) } ?? false
    }
}

/// The budget of one unit, or of the org.
public struct UnitBudget: Decodable, Equatable, Sendable {
    public enum State: String, OpenWireEnum {
        case ok, warning, over
        /// A state a newer node names: said as no state, never taken for `ok`.
        case unknown
    }

    /// The unit's id; `nil` for the org's row.
    public let unit: String?
    /// The unit's weekly budget in whole US dollars; `nil` for a unit with none, which is not a budget of 0.
    public let capUsd: Int?
    /// The week's cost at API prices, of every team in the unit and below it.
    public let spentUsd: Double
    /// Left out for a row with no budget.
    public let state: State?
    /// The usage of a team could not be read: `spentUsd` is a lower bound.
    public let isPartial: Bool
    /// The sum of the budgets of the units directly below that have one; `nil` when none has.
    public let givenUsd: Int?
    /// More was given to the units below than the unit has.
    public let isExceeded: Bool

    private enum Keys: String, CodingKey { case unit, capUsd, spentUsd, state, partial, givenUsd, exceeded }

    public init(unit: String?, capUsd: Int?, spentUsd: Double, state: State?, isPartial: Bool = false, givenUsd: Int? = nil, isExceeded: Bool = false) {
        self.unit = unit
        self.capUsd = capUsd
        self.spentUsd = spentUsd
        self.state = state
        self.isPartial = isPartial
        self.givenUsd = givenUsd
        self.isExceeded = isExceeded
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        unit = try container.decodeIfPresent(String.self, forKey: .unit)
        capUsd = try container.decodeIfPresent(Int.self, forKey: .capUsd)
        spentUsd = try container.decode(Double.self, forKey: .spentUsd)
        state = try container.decodeIfPresent(State.self, forKey: .state)
        // Left out when false, and only ever `true`.
        isPartial = try container.decodeIfPresent(Bool.self, forKey: .partial) == true
        givenUsd = try container.decodeIfPresent(Int.self, forKey: .givenUsd)
        isExceeded = try container.decodeIfPresent(Bool.self, forKey: .exceeded) == true
        let amounts = [spentUsd] + [capUsd, givenUsd].compactMap { $0.map(Double.init) }
        guard amounts.allSatisfy({ $0.isFinite && $0 >= 0 }) else {
            throw DecodingError.dataCorruptedError(forKey: .spentUsd, in: container, debugDescription: "an amount is not a sum of money")
        }
        // A state is told for a budget and only for one; the excess is told exactly when what was given is more than the unit has.
        guard (capUsd == nil) == (state == nil), isExceeded == (capUsd.flatMap { cap in givenUsd.map { $0 > cap } } ?? false) else {
            throw DecodingError.dataCorruptedError(forKey: .state, in: container, debugDescription: "a row contradicts itself")
        }
    }
}
