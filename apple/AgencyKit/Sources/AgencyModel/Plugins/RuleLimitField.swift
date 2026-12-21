import AgencyAPI
import Foundation

/// One rule of a plugin on a unit, as the sheet's field for its limit holds it (the owner's mock, 「守る決まり」): what the rule is, the limit the owner typed, and what stands when they typed
/// none. The node decides everything else (whether the rule is kept, the figures); this is only the typing.
public struct RuleLimitField: Equatable, Identifiable, Sendable {
    /// What a rule's limit bounds: a maximum is kept at or below it, a minimum at or above it.
    public enum Kind: Equatable, Sendable { case atMost, atLeast }
    /// The unit a rule's limit is in.
    public enum Measure: String, Equatable, Sendable { case count, percent, seconds, ratio }

    public let rule: String
    public let label: String
    public let kind: Kind
    public let measure: Measure
    /// The limit the plugin gives when the owner gives none (the limit in force of a rule the owner set none of), as the node wrote it; `nil` when there is none, and then the rule is not
    /// watched.
    public let standing: String?
    /// What the owner typed: empty for no limit of their own.
    public var entry: String
    /// The unit a duration is typed in; read only for a rule of seconds.
    public var duration: LimitEntry.Unit
    /// The limit the node holds for the owner, and what was in the field when the sheet opened: a field left as it was sends the limit as it was held, byte for byte.
    private let held: String?
    private let opened: Opened

    private struct Opened: Equatable, Sendable {
        let entry: String
        let duration: LimitEntry.Unit
    }

    public var id: String { rule }

    /// The field of a rule the sheet can edit, or `nil` for one it cannot (a kind or a unit this release does not know: its limit is sent back as it was held, never changed).
    init?(rule panelRule: PanelRule, held limits: [RuleLimit]) {
        guard let kind = Self.kind(of: panelRule.kind), let measure = Measure(rawValue: panelRule.unit) else { return nil }
        let own = limits.first { $0.rule == panelRule.rule }?.limit
        let shown = own.map { LimitEntry.entry(of: $0, unit: panelRule.unit) } ?? (text: "", duration: .second)
        (rule, label, self.kind, self.measure) = (panelRule.rule, panelRule.label, kind, measure)
        standing = own == nil ? panelRule.limit : nil
        (entry, duration, held) = (shown.text, shown.duration, own)
        opened = Opened(entry: shown.text, duration: shown.duration)
    }

    private static func kind(of word: String) -> Kind? {
        switch word {
        case "atMost": .atMost
        case "atLeast": .atLeast
        default: nil
        }
    }

    /// What the field says to send: the limit of the owner's own, or `nil` for none (which gives the rule's own limit back, or none), or why what was typed is not taken. A field left as it was
    /// sends what the node held.
    public var limit: Result<String?, LimitEntry.Problem> {
        if Opened(entry: entry, duration: duration) == opened { return .success(held) }
        return LimitEntry.limit(from: entry, unit: measure.rawValue, duration: duration)
    }

    /// Whether the owner has typed a limit of their own.
    public var hasEntry: Bool { !entry.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    /// Why what was typed is not taken, or `nil` when it is, or when nothing is typed.
    public var problem: LimitEntry.Problem? {
        if case .failure(let problem) = limit { problem } else { nil }
    }
}
