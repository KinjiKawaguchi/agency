import AgencyAPI
import Foundation

/// A request the node filed itself because a plugin's rule is broken (`TeamSnapshot.ruleRequests`: the node's own record, never the author's name, which a team's runtime can write too).
/// It is the owner's to read and not to decide: it has no option, and the node closes it when the rule is kept again. It names the unit and the plugin only, never the rule or a figure.
public struct RuleRequest: Equatable, Sendable {
    /// The plugin's and the unit's labels, read out of the title the node wrote; `nil` when the title is not in that form, and then the card says the node's own title.
    public let names: Names?
    /// When the breaking was filed.
    public let since: Instant

    public struct Names: Equatable, Sendable {
        public let plugin: String
        public let unit: String
    }

    public init(title: String, since: Instant) {
        names = Self.names(in: title)
        self.since = since
    }

    private static let opening = "A rule of \""
    private static let middle = "\" is broken in "

    /// The labels of a title in the node's words, `A rule of "<plugin>" is broken in <unit>` (docs/protocol.md, "When a rule breaks"). Each label is the owner's own text and may hold a quote, so the
    /// unit is what follows the last `" is broken in `; a title that is not in this form, or that names nothing, gives `nil`.
    static func names(in title: String) -> Names? {
        guard title.hasPrefix(opening), let split = title.range(of: middle, options: .backwards) else { return nil }
        let start = title.index(title.startIndex, offsetBy: opening.count)
        guard split.lowerBound >= start else { return nil }
        let plugin = String(title[start..<split.lowerBound])
        let unit = String(title[split.upperBound...])
        guard !plugin.isEmpty, !unit.isEmpty else { return nil }
        return Names(plugin: plugin, unit: unit)
    }

    /// The title as the card says it: in words, with the unit and the plugin, or the node's own when it is not in the form above.
    public func title(node title: String) -> String {
        names.map { Ja.RuleRequest.title(unit: $0.unit, plugin: $0.plugin) } ?? title
    }
}
