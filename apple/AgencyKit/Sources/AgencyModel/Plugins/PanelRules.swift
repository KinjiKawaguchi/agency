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

    /// The parts a panel draws: those of an answer it has (current or stale), and none for one that is waiting or cannot be read, whatever else the node sent.
    public static func partsShown(of panel: Panel) -> [Explanation.Part] {
        switch panel.state {
        case .ok, .stale: panel.parts
        case .waiting, .unreadable, .unknown: []
        }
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

    /// What a panel says in the place of its answer: the sentence and what is said smaller under it. A current answer says nothing, and the parts are drawn.
    public static func notice(for standing: PanelStanding, in timeZone: TimeZone = .current) -> [String] {
        switch standing {
        case .waiting: [Ja.Plugins.waiting]
        case .ok: []
        case .stale(let readAt): Ja.Plugins.stale(at: readAt.map { JaFormat.slashDateTime($0, in: timeZone) })
        case .unreadable(.timedOut): Ja.Plugins.timedOut
        case .unreadable(.failed): Ja.Plugins.failed
        case .unreadable(.badAnswer): Ja.Plugins.badAnswer
        case .unreadable(.keyMissing): Ja.Plugins.keyMissing
        case .unreadable(.settingsChanged): Ja.Plugins.settingsChanged
        case .unreadable(nil): Ja.Plugins.cannotRead
        }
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

    /// A figure the node gave with its unit, for a rule's line: a count in 件, a percentage with %, a ratio as it is, and a time in the largest of days, hours, minutes and seconds
    /// that is at least one (one decimal at most). A figure that is not a number is drawn as it came: the app never makes one up.
    public static func figure(_ text: String, unit: String) -> String {
        switch unit {
        case "count": return "\(text) 件"
        case "percent": return "\(text)%"
        case "seconds": return duration(text)
        default: return text
        }
    }

    private static func duration(_ text: String) -> String {
        guard let seconds = Decimal(string: text, locale: Locale(identifier: "en_US_POSIX")) else { return text }
        let steps: [(Decimal, String)] = [(86_400, "日"), (3_600, "時間"), (60, "分")]
        let (size, word) = steps.first { seconds >= $0.0 } ?? (1, "秒")
        var scaled = seconds / size
        var rounded = Decimal()
        NSDecimalRound(&rounded, &scaled, 1, .plain)
        return "\(NSDecimalNumber(decimal: rounded).stringValue) \(word)"
    }

    /// The line of figures under a rule: what the node read and the limit, only where it gave them. A rule with no limit says so; one that was not read gives no figure.
    public static func figures(of rule: PanelRule) -> String? {
        switch standing(of: rule) {
        case .off: return Ja.Plugins.noLimitGiven
        case .unknown: return nil
        case .kept, .broken:
            guard let measure = rule.measure, let limit = rule.limit else { return nil }
            return Ja.Plugins.figures(now: figure(measure, unit: rule.unit), limit: figure(limit, unit: rule.unit))
        }
    }
}
