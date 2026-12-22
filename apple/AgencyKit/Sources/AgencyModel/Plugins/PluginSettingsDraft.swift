import AgencyAPI
import Foundation

/// What the owner can change of a plugin on a unit (the 設定 sheet of the owner's mock): how often it is read, the limits of its rules, and whether a broken rule marks the unit in the
/// tree. What the node gave back of the attachment is sent again as it came, so that a save drops nothing: its settings, and its own limits that the owner did not touch (never
/// `rules[].limit`, the one in force, which may be a rule's default and would turn every default into the owner's limit).
public struct PluginSettingsDraft: Equatable, Sendable {
    /// The word of `onBroken` that marks the unit; the only one the node takes in this version.
    static let markWord = "mark"
    /// The two intervals the mock offers, in seconds.
    static let offered = [3_600, 86_400]

    public var everySeconds: Int
    public var marks: Bool
    /// The rules the sheet can set a limit of, in the node's order, each with what the owner typed. A rule of a kind or a unit this release does not know is not here, and its held limit is
    /// sent back unchanged.
    public var rules: [RuleLimitField]
    private let held: Held

    /// What the attachment holds that the sheet does not change.
    private struct Held: Equatable, Sendable {
        let everySeconds: Int
        let onBroken: [String]
        let limits: [RuleLimit]
        let settings: [String: SettingValue]?
    }

    /// The sheet of a panel, or `nil` where it is not offered: a panel attached to a unit above (nothing below changes it), and one that did not give the attachment back (an older node,
    /// or an attachment of which the node says nothing), since a save would then drop what it holds.
    public init?(panel: Panel, in unit: String) {
        guard !PanelRules.isReference(panel, in: unit), let onBroken = panel.onBroken, let limits = panel.limits else { return nil }
        held = Held(everySeconds: panel.everySeconds, onBroken: onBroken, limits: limits, settings: panel.settings)
        everySeconds = panel.everySeconds
        marks = onBroken.contains(Self.markWord)
        rules = panel.rules.compactMap { RuleLimitField(rule: $0, held: limits) }
    }

    /// Whether every limit typed is one the node takes: a save with one that is not is not offered.
    public var canSave: Bool { rules.allSatisfy { $0.problem == nil } }

    /// The intervals to choose from: the two of the mock, and the current one besides when it is neither, so that a value set elsewhere is not lost by choosing.
    public var intervals: [Int] {
        Self.offered.contains(held.everySeconds) ? Self.offered : (Self.offered + [held.everySeconds]).sorted()
    }

    /// The attachment to send: the interval, the limits and the mark chosen, and the rest as the node gave it back. Words of `onBroken` this release does not know are kept.
    public var input: PluginAttachInput {
        let others = held.onBroken.filter { $0 != Self.markWord }
        return PluginAttachInput(settings: held.settings, limits: limits, onBroken: (marks ? [Self.markWord] : []) + others, everySeconds: everySeconds)
    }

    /// The limits to send: those held keep their place, each replaced by what its field says (and dropped where the field is empty), those of a rule the sheet cannot set stay as held, and a
    /// limit typed for a rule that had none comes last. A limit that is not taken keeps what was held (the sheet does not offer a save then).
    private var limits: [RuleLimit] {
        let fields = Dictionary(uniqueKeysWithValues: rules.map { ($0.rule, $0) })
        let kept = held.limits.compactMap { held -> RuleLimit? in
            guard let field = fields[held.rule] else { return held }
            return Self.limit(of: field) ?? (field.problem == nil ? nil : held)
        }
        let heldRules = Set(held.limits.map(\.rule))
        return kept + rules.filter { !heldRules.contains($0.rule) }.compactMap { Self.limit(of: $0) }
    }

    private static func limit(of field: RuleLimitField) -> RuleLimit? {
        guard case .success(let text?) = field.limit else { return nil }
        return RuleLimit(rule: field.rule, limit: text)
    }
}
