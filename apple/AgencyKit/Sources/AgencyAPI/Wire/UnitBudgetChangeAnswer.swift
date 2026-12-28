import Foundation

/// What the node answers to a unit's budget set or taken away by the owner's app (`docs/protocol.md`, "A unit's budget, from the owner's client"): `202` while the root's key has
/// not signed it (`held`), and `200` when it signed at once (`changed`). Both name in `exceeded` the units whose units below are given more than their own budget once the change is
/// made; the change is made all the same. It is read as the web reads it (`web/src/pages/org-chart/ui/tabs/budget/budgetChanges.ts`): an answer of neither shape is a failed write, never a change
/// taken for made.
public enum UnitBudgetChangeAnswer: Decodable, Equatable, Sendable {
    case held(pending: String, exceeded: [String])
    case changed(org: String, unit: String, version: Int, exceeded: [String])

    private enum Keys: String, CodingKey { case pending, message, org, unit, version, exceeded }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let exceeded = try container.decode([String].self, forKey: .exceeded)
        guard !exceeded.contains(where: \.isEmpty) else {
            throw DecodingError.dataCorruptedError(forKey: .exceeded, in: container, debugDescription: "an exceeded unit with no id")
        }
        if container.contains(.pending) {
            let pending = try container.decode(String.self, forKey: .pending)
            // The node's own message is read so that an answer without one is no held change; the app says its own words (`Ja.UnitBudgetEditor`), never the node's.
            guard !pending.isEmpty, try !container.decode(String.self, forKey: .message).isEmpty, !container.contains(.version) else {
                throw DecodingError.dataCorruptedError(forKey: .pending, in: container, debugDescription: "a held change that is not one")
            }
            self = .held(pending: pending, exceeded: exceeded)
            return
        }
        let version = try container.decode(Int.self, forKey: .version)
        guard version >= 0 else {
            throw DecodingError.dataCorruptedError(forKey: .version, in: container, debugDescription: "a version below 0")
        }
        self = .changed(org: try container.decode(String.self, forKey: .org), unit: try container.decode(String.self, forKey: .unit), version: version, exceeded: exceeded)
    }

    /// The units that exceed their own budget once the change is made.
    public var exceeded: [String] {
        switch self {
        case .held(_, let exceeded), .changed(_, _, _, let exceeded): exceeded
        }
    }

    public var isHeld: Bool {
        if case .held = self { true } else { false }
    }

    /// The answer for the org and the unit that were asked: a signed version of another org or unit is not this change.
    func checked(org: String, unit: String) throws -> UnitBudgetChangeAnswer {
        if case .changed(let answered, let answeredUnit, _, _) = self, answered != org || answeredUnit != unit {
            throw NodeError.unreadable("a signed budget change of another org or unit")
        }
        return self
    }
}
