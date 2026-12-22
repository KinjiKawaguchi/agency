import AgencyAPI
import Foundation

/// What a unit's plugins say, put into the few things a screen draws, and nothing else: the node decides (a panel's state, a rule's state, whether a unit is marked) and the app does not
/// work any of it out again (the web's `panelRules.ts`). A word the node sends that this release does not know is never drawn as the good one: an unknown panel state is "cannot be read",
/// an unknown rule state is "unknown".
public enum PanelRules {
    /// The reasons the node gives for a panel it cannot read: its own words, never a plugin's.
    public enum ReadFailure: Equatable, Sendable {
        case timedOut, failed, badAnswer, keyMissing, settingsChanged
    }

    /// How a panel stands, with what it is drawn by. `stale` is the last good answer: it carries its time and is never drawn as current.
    public enum PanelStanding: Equatable, Sendable {
        case waiting
        case ok(readAt: Date?)
        case stale(readAt: Date?)
        /// `nil` for a reason this release does not know, or none: it is "cannot be read", never current.
        case unreadable(ReadFailure?)
    }

    public static func standing(of panel: Panel) -> PanelStanding {
        switch panel.state {
        case .waiting: return .waiting
        case .ok: return .ok(readAt: panel.readTime)
        case .stale: return .stale(readAt: panel.readTime)
        case .unreadable, .unknown: return .unreadable(failure(of: panel.reason))
        }
    }

    private static func failure(of reason: UnreadableReason?) -> ReadFailure? {
        switch reason {
        case .timedOut: .timedOut
        case .failed: .failed
        case .badAnswer: .badAnswer
        case .keyMissing: .keyMissing
        case .settingsChanged: .settingsChanged
        case .unknown, nil: nil
        }
    }

    /// The parts a panel draws: those of a current answer and of the last good one, and none for one that is waiting or cannot be read, whatever else the node sent. The last good one is
    /// drawn only under the words that say when it was read (`PanelBody.stale`), never as current. A panel has no `mock` among them (the node never gives one, and it is left out where
    /// it is read).
    public static func partsShown(of panel: Panel) -> [Explanation.Part] {
        panel.state == .ok || panel.state == .stale ? panel.parts : []
    }

    /// What a panel's body says: the bars of a read that has not ended, the parts of a current answer, those of the last good one with its time, or why it cannot be read (the web's
    /// `PanelBody`).
    public enum PanelBody: Equatable, Sendable {
        case waiting
        case parts([Explanation.Part])
        /// `readAt` is `nil` where the node gave no time this release can read.
        case stale(readAt: Date?, parts: [Explanation.Part])
        case unread(ReadFailure?)
    }

    public static func body(of panel: Panel) -> PanelBody {
        switch standing(of: panel) {
        case .waiting: .waiting
        case .ok: .parts(partsShown(of: panel))
        case .stale(let readAt): .stale(readAt: readAt, parts: partsShown(of: panel))
        case .unreadable(let failure): .unread(failure)
        }
    }

    /// The plugins the sheet that adds one lists: those that are on and that can be attached without the owner typing a setting, which is every plugin whose settings all have a
    /// default (a plugin with none has none to type). A plugin that needs a setting typed is not listed, since the sheet has no field for it.
    public static func attachable(_ plugins: [PluginEntry]) -> [PluginEntry] {
        plugins.filter { $0.isOn && $0.settings.allSatisfy(\.hasDefault) }
    }

    /// Whether the panel is attached to a unit above the one shown: the unit shows it as a reference, with no way to change or remove it.
    public static func isReference(_ panel: Panel, in unit: String) -> Bool { panel.unit != unit }

    /// Where a rule stands as the unit's tab says it. Only the node's `ok` is kept: `unknown` is never kept, and nor is a word this release does not know.
    public enum RuleStanding: Equatable, Sendable {
        case kept, broken, off, unknown
    }

    public static func standing(of rule: PanelRule) -> RuleStanding {
        switch rule.state {
        case .ok: .kept
        case .broken: .broken
        case .off: .off
        case .unknown, .other: .unknown
        }
    }

    /// A rule to keep, with the plugin it is of and where that plugin is attached.
    public struct RuleToKeep: Equatable, Sendable {
        public let plugin: String
        public let pluginLabel: String
        /// The unit the plugin is attached to.
        public let attachedTo: String
        public let isReference: Bool
        public let rule: PanelRule
        public let standing: RuleStanding

        public init(plugin: String, pluginLabel: String, attachedTo: String, isReference: Bool, rule: PanelRule, standing: RuleStanding) {
            self.plugin = plugin
            self.pluginLabel = pluginLabel
            self.attachedTo = attachedTo
            self.isReference = isReference
            self.rule = rule
            self.standing = standing
        }
    }

    /// The rules of a unit's panels, in the node's order (the nearest attachment first, each plugin's rules as it lists them), apart from the targets of its KPIs.
    public static func rulesToKeep(_ panels: [Panel], in unit: String) -> [RuleToKeep] {
        panels.flatMap { panel in
            panel.rules.map { RuleToKeep(plugin: panel.plugin, pluginLabel: panel.label, attachedTo: panel.unit, isReference: isReference(panel, in: unit), rule: $0, standing: standing(of: $0)) }
        }
    }

    /// The units the org tree marks with "!": exactly those the node says `marked` for. A count of broken rules marks nothing, and a unit the node leaves `marked` out for is not marked.
    public static func markedUnits(_ org: OrgPlugins) -> Set<String> {
        Set(org.attachments.filter { $0.marked == true }.map(\.unit))
    }

    /// What breaks a rule, only for a rule the node says is broken and only when the plugin named some: the names are the first the plugin gave and the count is the node's.
    public static func beyond(of rule: RuleToKeep) -> Beyond? {
        guard rule.standing == .broken, let beyond = rule.rule.beyond, !beyond.items.isEmpty else { return nil }
        return beyond
    }

    /// 「守れていない: a、b」, and 「ほか N つ」 at its end when the node counts more than the names it gave.
    public static func beyondLine(_ beyond: Beyond) -> String {
        let more = beyond.count - beyond.items.count
        return Ja.Plugins.beyondLabel + " " + (beyond.items + (more > 0 ? [Ja.Plugins.beyondMore(more)] : [])).joined(separator: Ja.Plugins.beyondSeparator)
    }

    /// The word a rule's state is said by.
    public static func word(for standing: RuleStanding) -> String {
        switch standing {
        case .kept: Ja.Plugins.kept
        case .broken: Ja.Plugins.broken
        case .off: Ja.Plugins.noLimit
        case .unknown: Ja.Plugins.notRead
        }
    }

    /// A figure the node gave in its rule's unit: a count in 件, a percentage with %, a ratio as it is, and a time of seconds in seconds under a minute and then in the unit that reads
    /// best (minutes under an hour, hours under two days, days above). A figure that is not a number is left as the node wrote it.
    public static func figureText(unit: String, value: String) -> String {
        switch unit {
        case "seconds":
            guard let seconds = number(value) else { return value }
            return seconds < 60 ? Ja.Plugins.seconds(tidy(seconds)) : duration(seconds)
        case "count": return Ja.Plugins.count(value)
        case "percent": return Ja.Plugins.percent(value)
        default: return value
        }
    }

    /// The figures a rule shows under its name: what the node read where it gave one, and the limit where there is one, named by the rule's kind (上限 for a maximum, 下限 for a
    /// minimum); a rule with no limit says so, and one that was not read has no figure made up for it. The limit of a kind this release does not know is left out: 上限 or 下限 would
    /// say a direction it does not know.
    public static func figures(of rule: PanelRule) -> [String] {
        let now = rule.measure.map { [Ja.Plugins.now(figureText(unit: rule.unit, value: $0))] } ?? []
        guard let words = limitWords(of: rule.kind) else { return now }
        if let limit = rule.limit { return now + [words.limit(figureText(unit: rule.unit, value: limit))] }
        return standing(of: rule) == .off ? now + [words.none] : now
    }

    /// The words of a kind's limit: `nil` for a kind this release does not know.
    private static func limitWords(of kind: String) -> (limit: (String) -> String, none: String)? {
        switch kind {
        case "atMost": return (Ja.Plugins.limit, Ja.Plugins.noLimitGiven)
        case "atLeast": return (Ja.Plugins.minimum, Ja.Plugins.noMinimumGiven)
        default: return nil
        }
    }

    /// A span in the unit that reads best: minutes under an hour, hours under two days, days above.
    private static func duration(_ seconds: Double) -> String {
        if seconds < 3_600 { return "\(rounded(seconds / 60))\(Ja.Plugins.minute)" }
        if seconds < 2 * 86_400 { return "\(tidy(seconds / 3_600))\(Ja.Plugins.hour)" }
        return "\(tidy(seconds / 86_400))\(Ja.Plugins.day)"
    }

    /// One decimal under ten, none above, and no trailing ".0": 0.5, 1.2, 12.
    private static func tidy(_ value: Double) -> String {
        value >= 10 ? rounded(value) : rounded(value, decimals: 1)
    }

    /// Rounded half up, as the web's `Math.round` does, and written without a trailing ".0".
    private static func rounded(_ value: Double, decimals: Int = 0) -> String {
        let scale = pow(10, Double(decimals))
        let result = (value * scale + 0.5).rounded(.down) / scale
        return result == result.rounded() ? String(format: "%.0f", result) : String(result)
    }

    /// What a number reads as in the web's `Number(text)`: a finite number, the empty text as 0.
    private static func number(_ text: String) -> Double? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { return 0 }
        guard let value = Double(trimmed), value.isFinite else { return nil }
        return value
    }
}
