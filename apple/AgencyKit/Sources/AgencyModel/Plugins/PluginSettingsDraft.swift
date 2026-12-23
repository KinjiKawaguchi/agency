import AgencyAPI
import Foundation

/// What the owner can change of a plugin on a unit (the 設定 sheet of the owner's mock): how often it is read, the limits of its rules, the plugin's own settings, and whether a broken rule
/// marks the unit in the tree. What the node gave back of the attachment is sent again as it came, so that a save drops nothing: its settings and its own limits that the owner did not
/// touch (never `rules[].limit`, the one in force, which may be a rule's default and would turn every default into the owner's limit).
public struct PluginSettingsDraft: Equatable, Sendable {
    /// The words of `onBroken` the sheet sets: the unit is marked in the org tree, the owner is notified, a request is filed in the inbox.
    static let markWord = "mark"
    static let notifyWord = "notify"
    static let requestWord = "request"
    /// The two intervals the mock offers, in seconds.
    static let offered = [3_600, 86_400]

    public var everySeconds: Int
    public var marks: Bool
    /// Whether a broken rule notifies the owner, and whether it files a request in the inbox: set only where the node lists `ruleActions` (`offersActions`), and otherwise as they were held.
    public var notifies: Bool
    public var requests: Bool
    /// Whether the node takes `notify` and `request`, and so whether the sheet offers them.
    public let offersActions: Bool
    /// The rules the sheet can set a limit of, in the node's order, each with what the owner typed. A rule of a kind or a unit this release does not know is not here, and its held limit is
    /// sent back unchanged.
    public var rules: [RuleLimitField]
    /// The plugin's own settings, in the order it describes them, each with what the owner typed. None for a plugin that uses keys (the node gives no settings back for it, and says that
    /// none are offered), and none while the plugin's description is not known; a setting of a kind this release does not know is not here, and its held value is sent back unchanged.
    public var settings: [SettingField]
    /// Whether the plugin changed its settings since this attachment was made: the node cannot read it as it is, and a save that is checked makes it read again.
    public let settingsChanged: Bool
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
    public init?(panel: Panel, in unit: String, specs: [SettingSpec] = [], offersActions: Bool = false) {
        guard !PanelRules.isReference(panel, in: unit), let onBroken = panel.onBroken, let limits = panel.limits else { return nil }
        held = Held(everySeconds: panel.everySeconds, onBroken: onBroken, limits: limits, settings: panel.settings)
        everySeconds = panel.everySeconds
        marks = onBroken.contains(Self.markWord)
        notifies = onBroken.contains(Self.notifyWord)
        requests = onBroken.contains(Self.requestWord)
        self.offersActions = offersActions
        rules = panel.rules.compactMap { RuleLimitField(rule: $0, held: limits) }
        settings = panel.settings.map { values in specs.compactMap { SettingField(spec: $0, held: values[$0.name]) } } ?? []
        settingsChanged = panel.reason == .settingsChanged
    }

    /// Whether every limit and setting typed is one the node takes: a save with one that is not is not offered.
    public var canSave: Bool { rules.allSatisfy { $0.problem == nil } && settings.allSatisfy { $0.problem == nil } }

    /// The intervals to choose from: the two of the mock, and the current one besides when it is neither, so that a value set elsewhere is not lost by choosing.
    public var intervals: [Int] {
        Self.offered.contains(held.everySeconds) ? Self.offered : (Self.offered + [held.everySeconds]).sorted()
    }

    /// The attachment to send: the interval, the limits and the mark chosen, and the rest as the node gave it back. Words of `onBroken` this release does not know are kept.
    public var input: PluginAttachInput {
        let known = [Self.markWord, Self.notifyWord, Self.requestWord]
        let others = held.onBroken.filter { !known.contains($0) }
        let chosen = zip(known, [marks, notifies, requests]).filter(\.1).map(\.0)
        return PluginAttachInput(settings: values, limits: limits, onBroken: chosen + others, everySeconds: everySeconds)
    }

    /// The settings to send: those held, each replaced by what its field says (and dropped where the field is empty, so that the plugin's default applies); a setting without a field stays as
    /// held, and a plugin that gave none back gets none. A value that is not taken keeps what was held (the sheet does not offer a save then).
    private var values: [String: SettingValue]? {
        guard let held = held.settings else { return nil }
        return settings.reduce(into: held) { result, field in
            guard case .success(let value) = field.value else { return }
            result[field.name] = value
        }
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
