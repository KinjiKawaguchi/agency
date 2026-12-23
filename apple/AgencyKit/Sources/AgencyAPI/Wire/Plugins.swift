import AgencyProtocol
import Foundation

/// Where a plugin's panel stands (`docs/protocol.md`, "Plugins"): before the first read has ended, a current answer, the last good answer older than three times `everySeconds`, or no answer to show.
public enum PanelState: Decodable, Equatable, Sendable {
    case waiting, ok, stale, unreadable
    case unknown(String)

    public init(from decoder: any Decoder) throws {
        let word = try decoder.singleValueContainer().decode(String.self)
        self = ["waiting": .waiting, "ok": .ok, "stale": .stale, "unreadable": .unreadable][word] ?? .unknown(word)
    }
}

/// Why a panel is `unreadable`: words of the node's own, never a plugin's.
public enum UnreadableReason: Decodable, Equatable, Sendable {
    case timedOut, failed, badAnswer, keyMissing, settingsChanged
    case unknown(String)

    public init(from decoder: any Decoder) throws {
        let word = try decoder.singleValueContainer().decode(String.self)
        self = ["timedOut": .timedOut, "failed": .failed, "badAnswer": .badAnswer, "keyMissing": .keyMissing, "settingsChanged": .settingsChanged][word] ?? .unknown(word)
    }
}

/// Where a rule stands after a read, as the node decides it.
public enum RuleState: Decodable, Equatable, Sendable {
    case ok, broken, off, unknown
    /// A word this release does not know.
    case other(String)

    public init(from decoder: any Decoder) throws {
        let word = try decoder.singleValueContainer().decode(String.self)
        self = ["ok": .ok, "broken": .broken, "off": .off, "unknown": .unknown][word] ?? .other(word)
    }
}

/// The items that break a rule, for a rule the node says is broken: how many of the measure's items are beyond the limit, and the names of the first of them, which can be fewer than
/// the count. Both are the node's; the app counts nothing itself.
public struct Beyond: Decodable, Equatable, Sendable {
    public let count: Int
    public let items: [String]

    private enum Keys: String, CodingKey { case count, items }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        count = try container.decode(Int.self, forKey: .count)
        items = try container.decode([Shown].self, forKey: .items).map(\.wrappedValue)
    }

    public init(count: Int, items: [String]) {
        self.count = count
        self.items = items
    }
}

/// A rule on a panel. `measure` and `limit` are the node's decimal text (a `TargetValue`), never turned into a number; `measure` is left out for a rule that is `unknown`.
public struct PanelRule: Decodable, Equatable, Sendable {
    public let rule: String
    @Shown public private(set) var label: String
    /// `atMost` or `atLeast`; a word this release does not know is kept as it came.
    public let kind: String
    /// `count`, `percent`, `seconds` or `ratio`; a word this release does not know is kept as it came.
    public let unit: String
    public let state: RuleState
    @ShownIfPresent public private(set) var measure: String?
    @ShownIfPresent public private(set) var limit: String?
    /// Only for a `broken` rule whose measure named items beyond the limit.
    public let beyond: Beyond?
}

/// A plugin's panel on a unit: attached to it (`unit` is that unit) or to a unit above it.
public struct Panel: Decodable, Equatable, Sendable {
    public let plugin: String
    @Shown public private(set) var label: String
    @Shown public private(set) var reads: String
    /// Where it is attached.
    public let unit: String
    public let everySeconds: Int
    public let state: PanelState
    public let reason: UnreadableReason?
    /// The time of the answer, as the node wrote it; `Panel.readTime` reads it.
    public let readAt: String?
    /// The parts of the answer, in order. A part of a type this release does not know, or one that does not parse, is left out, and so is a `mock` (the node never gives one): the page of
    /// a design is never drawn from a plugin.
    public let parts: [Explanation.Part]
    public let rules: [PanelRule]
    /// What the attachment holds, given back so that a save that sends it again drops nothing: only on the panel of the unit's own attachment, never on one attached above, and `nil`
    /// there. `onBroken` is empty when the owner marked nothing (so a missing one never means empty), `limits` are the owner's own limits and not `rules[].limit` (the one in force, which
    /// may be a rule's default), and `settings` are those of a plugin with no keys: left out for one that has keys, which also says that none are offered.
    public let onBroken: [String]?
    public let limits: [RuleLimit]?
    public let settings: [String: SettingValue]?

    private enum Keys: String, CodingKey { case plugin, label, reads, unit, everySeconds, state, reason, readAt, parts, rules, onBroken, limits, settings }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        plugin = try container.decode(String.self, forKey: .plugin)
        _label = try container.decode(Shown.self, forKey: .label)
        _reads = try container.decode(Shown.self, forKey: .reads)
        unit = try container.decode(String.self, forKey: .unit)
        everySeconds = try container.decode(Int.self, forKey: .everySeconds)
        state = try container.decode(PanelState.self, forKey: .state)
        reason = try? container.decodeIfPresent(UnreadableReason.self, forKey: .reason)
        readAt = try container.decodeIfPresent(String.self, forKey: .readAt)
        let slots = try container.decodeIfPresent([Lenient<PartSlot>].self, forKey: .parts) ?? []
        parts = slots.compactMap { $0.value?.part }.filter { if case .mock = $0 { false } else { true } }
        rules = try container.decode([PanelRule].self, forKey: .rules)
        onBroken = try container.decodeIfPresent([String].self, forKey: .onBroken)
        limits = try container.decodeIfPresent([RuleLimit].self, forKey: .limits)
        settings = try container.decodeIfPresent([String: SettingValue].self, forKey: .settings)
    }

    /// The time of the answer; `nil` when the panel has none or the node wrote it in a form that cannot be read.
    public var readTime: Date? { readAt.flatMap(Timestamp.date(from:)) }
}

/// `GET /api/orgs/<org>/units/<unit>/plugins`: a panel for each plugin that is on and attached to the unit or to a unit above it, nearest first.
public struct UnitPlugins: Decodable, Equatable, Sendable {
    public let org: String
    public let unit: String
    public let panels: [Panel]
}

/// An attachment of an org's plugin that is on, for the org tree: its panel's state, how many of its rules are broken and unknown, and whether the tree marks its unit.
public struct OrgAttachment: Decodable, Equatable, Sendable {
    public let unit: String
    public let plugin: String
    public let state: PanelState
    public let broken: Int
    public let unknown: Int
    /// Whether the org tree marks the unit: the node decides it (a rule is broken and the attachment's `onBroken` holds `mark`). `nil` when it is left out, and then nothing is marked.
    public let marked: Bool?
}

/// `GET /api/orgs/<org>/plugins`.
public struct OrgPlugins: Decodable, Equatable, Sendable {
    public let org: String
    public let attachments: [OrgAttachment]
}

/// A key a plugin uses, by the words the owner sees, and whether its variable is set and long enough. It has no member that could hold a value.
public struct PluginKey: Decodable, Equatable, Sendable {
    @Shown public private(set) var name: String
    public let isSet: Bool
}

/// A unit of an org of the node's account.
public struct UnitRef: Decodable, Equatable, Sendable {
    public let org: String
    public let unit: String

    public init(org: String, unit: String) {
        self.org = org
        self.unit = unit
    }
}

/// The language the node is asked to word a built-in plugin's parts in (`lang` of the unit's panel read). Only the two the node knows; any other word it takes as English.
public enum PanelLanguage: String, Sendable {
    case english = "en"
    case japanese = "ja"
}

/// A setting a plugin takes, as the sheet that attaches it needs it: its name, the words to choose from for a `choice`, and the default the plugin gives for it. A setting this app cannot read
/// leaves the plugin out of the list.
public struct SettingSpec: Decodable, Equatable, Sendable {
    public let name: String
    @Shown public private(set) var label: String
    /// `text`, `integer`, `lines`, `url` or `choice`; a word this release does not know is kept as it came.
    public let kind: String
    /// What a `choice` is one of, in the plugin's order; empty for any other kind.
    public let choices: [String]
    /// Whether the plugin gives a value for it when the owner gives none.
    public let hasDefault: Bool
    /// That value, when it is of a form this app reads (a text, a whole number or lines).
    public let defaultValue: SettingValue?

    private enum Keys: String, CodingKey { case name, label, kind, choices, `default` }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        name = try container.decode(String.self, forKey: .name)
        _label = try container.decode(Shown.self, forKey: .label)
        kind = try container.decode(String.self, forKey: .kind)
        choices = try container.decodeIfPresent([Shown].self, forKey: .choices)?.map(\.wrappedValue) ?? []
        hasDefault = try container.contains(.default) && !container.decodeNil(forKey: .default)
        defaultValue = try? container.decodeIfPresent(SettingValue.self, forKey: .default)
    }
}

/// An available plugin, as the screens draw it: its id, its name, what it reads, whether it is on, its keys by name and whether each is set, the settings it takes, and the units it is
/// attached to. `keys` is `nil` when the node could not tell, which means the keys cannot be read, never that the plugin has none.
public struct PluginEntry: Decodable, Equatable, Sendable {
    public let id: String
    @Shown public private(set) var label: String
    @Shown public private(set) var reads: String
    public let isOn: Bool
    public let keys: [PluginKey]?
    public let settings: [SettingSpec]
    public let attachedTo: [UnitRef]

    /// Whether the plugin is attached to this unit already (a unit above does not count: it can be attached here as well).
    public func isAttached(to unit: String, in org: String) -> Bool {
        attachedTo.contains(UnitRef(org: org, unit: unit))
    }
}

/// `GET /api/plugins`: the node's own plugins, then those of `config.json` in its order. **A plugin this app cannot read (a member missing, a value of another type) is left out and the
/// others stay**; a list that is not a list fails the whole answer.
public struct PluginList: Decodable, Equatable, Sendable {
    public let plugins: [PluginEntry]

    private enum Keys: String, CodingKey { case plugins }

    public init(from decoder: any Decoder) throws {
        plugins = try decoder.container(keyedBy: Keys.self).decode([Lenient<PluginEntry>].self, forKey: .plugins).compactMap(\.value)
    }
}

/// A setting's value: a text (`text`, `url`, `choice`), a whole number (`integer`), or lines (`lines`).
public enum SettingValue: Codable, Equatable, Sendable {
    case text(String)
    case integer(Int)
    case lines([String])

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let number = try? container.decode(Int.self) { self = .integer(number) } else if let text = try? container.decode(String.self) { self = .text(text) } else { self = .lines(try container.decode([String].self)) }
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .text(let text): try container.encode(text)
        case .integer(let number): try container.encode(number)
        case .lines(let lines): try container.encode(lines)
        }
    }

    var json: JSONValue {
        switch self {
        case .text(let text): .string(text)
        case .integer(let number): .integer(number)
        case .lines(let lines): .array(lines.map { .string($0) })
        }
    }
}

/// The owner's limit of a rule, in the rule's unit, as the decimal text a `TargetValue` is.
public struct RuleLimit: Codable, Equatable, Sendable {
    public let rule: String
    public let limit: String

    public init(rule: String, limit: String) {
        self.rule = rule
        self.limit = limit
    }
}

/// A plugin attached to a unit, as the node keeps it and `PUT` answers it.
public struct PluginAttachment: Decodable, Equatable, Sendable {
    public let org: String
    public let unit: String
    public let plugin: String
    public let settings: [String: SettingValue]
    public let limits: [RuleLimit]
    /// What a broken rule does; `mark` is the only word in this version.
    public let onBroken: [String]
    public let everySeconds: Int
}

/// The body of `PUT /api/orgs/<org>/units/<unit>/plugins/<plugin>`: what is left `nil` is left out of the body. The node refuses `settings` for a plugin that has keys (400).
public struct PluginAttachInput: Equatable, Sendable {
    public var settings: [String: SettingValue]?
    public var limits: [RuleLimit]?
    public var onBroken: [String]?
    public var everySeconds: Int?

    public init(settings: [String: SettingValue]? = nil, limits: [RuleLimit]? = nil, onBroken: [String]? = nil, everySeconds: Int? = nil) {
        self.settings = settings
        self.limits = limits
        self.onBroken = onBroken
        self.everySeconds = everySeconds
    }

    var json: JSONValue {
        var members: [JSONValue.Member] = []
        if let settings { members.append(.init("settings", .object(settings.map { .init($0.key, $0.value.json) }))) }
        if let limits { members.append(.init("limits", .array(limits.map { .object([.init("rule", .string($0.rule)), .init("limit", .string($0.limit))]) }))) }
        if let onBroken { members.append(.init("onBroken", .array(onBroken.map { .string($0) }))) }
        if let everySeconds { members.append(.init("everySeconds", .integer(everySeconds))) }
        return .object(members)
    }
}

/// One element of a list that is left out when it does not read, so that one entry does not take the others with it.
private struct Lenient<Value: Decodable & Sendable>: Decodable, Sendable {
    let value: Value?

    init(from decoder: any Decoder) throws {
        value = try? decoder.singleValueContainer().decode(Value.self)
    }
}
