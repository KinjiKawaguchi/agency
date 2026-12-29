import AgencyProtocol
import Foundation

/// A change others asked the org's root key to sign, which its node holds until the owner signs it there (`agency root-sign`),
/// as `/api/me` lists it for the owner. The kind of change and the fields it is worded from are optional and open: an app
/// words a kind it knows from them, and says the node's own `what` for any other kind or when a field is missing.
public struct RootChangeRef: Decodable, Equatable, Sendable {
    public let id: String
    public let org: String
    /// What it changes, in the node's English words ("add member carol (Carol)"). The node always gives it; it is read as optional
    /// so that an entry the app can word from its kind and fields is not lost if a node leaves it out.
    public let what: String?
    /// When the node took the request (an RFC 3339 time, as the node wrote it).
    public let receivedAt: String
    /// `addMember`, `addDevice`, `removeDevice` or `renameDevice` for the kinds an app words itself; any other value is a kind it does not know.
    public let kind: String?
    /// The member it is for: the joiner for `addMember`; the owner of the device for the other three.
    public let member: String?
    /// The member's label for `addMember`; the device's label for `addDevice`; the new label for `renameDevice`.
    public let label: String?
    /// The device's id for `addDevice`, `removeDevice` and `renameDevice`: so that the device an owner approved is known to be held.
    public let device: String?
    /// The unit a `setUnitBudget` or `clearUnitBudget` is for.
    public let unit: String?
    /// The weekly budget in whole US dollars a `setUnitBudget` asks for.
    public let weeklyBudgetUsd: Int?
    /// The team an aim or a talk custody is of (`setAim`, `clearAim`, `setTalkCustody`).
    public let team: String?
    /// The project an aim is of, as the team's plan has it (`setAim`, `clearAim`): somebody's text.
    public let epic: String?
    /// The KPI an aim is at, or taken off, and the KPI of a target (`setAim`, `clearAim`, `setTarget`, `clearTarget`).
    public let kpi: String?
    /// The KPI a `setAim` moves the aim away from.
    public let replaces: String?
    /// The value a `setTarget` gives the target, as the decimal text the node wrote.
    public let value: String?
    /// The day by which a `setTarget` says the value is reached, `YYYY-MM-DD`.
    public let by: String?
    /// The custodies a `setTalkCustody` lets write to the team's agents (`hardware`, `browser`, `file`); left out when the node gives none or one that is not a list of texts.
    public let custody: [String]?
    /// What a held `unitChange` does, one change to a line, in the node's English; left out when the node gives none or one that is not a list of texts.
    public let changes: [String]?
    /// The KPI an `addKpi` asks for; left out when the node gives none or one without a name.
    public let newKpi: HeldNewKpi?

    public init(
        id: String, org: String, what: String? = nil, receivedAt: String,
        kind: String? = nil, member: String? = nil, label: String? = nil, device: String? = nil,
        unit: String? = nil, weeklyBudgetUsd: Int? = nil,
        team: String? = nil, epic: String? = nil, kpi: String? = nil, replaces: String? = nil, value: String? = nil, by: String? = nil,
        custody: [String]? = nil, changes: [String]? = nil, newKpi: HeldNewKpi? = nil
    ) {
        self.id = id
        self.org = org
        self.what = what
        self.receivedAt = receivedAt
        self.kind = kind
        self.member = member
        self.label = label
        self.device = device
        self.unit = unit
        self.weeklyBudgetUsd = weeklyBudgetUsd
        self.team = team
        self.epic = epic
        self.kpi = kpi
        self.replaces = replaces
        self.value = value
        self.by = by
        self.custody = custody
        self.changes = changes
        self.newKpi = newKpi
    }

    private enum Keys: String, CodingKey { case id, org, what, receivedAt, kind, member, label, device, unit, weeklyBudgetUsd, team, epic, kpi, replaces, value, by, custody, changes, newKpi }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        // Whatever the node's words name (a member's label, a device) is shown with its hidden characters as `?`.
        func text(_ key: Keys) -> String? { container.heldText(key) }
        // A list of texts: left out unless it is a list and every entry is a text, so that a change with a line it cannot read says the node's own words.
        func texts(_ key: Keys) -> [String]? {
            guard let list = (try? container.decodeIfPresent([String].self, forKey: key)).flatMap({ $0 }), !list.isEmpty, !list.contains(where: \.isEmpty) else { return nil }
            return list.map { NodeLabel.shown($0) }
        }
        guard let id = text(.id), let org = text(.org), let receivedAt = text(.receivedAt) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "A held root change names no id, org or time."))
        }
        self.init(
            id: id, org: org, what: text(.what), receivedAt: receivedAt,
            kind: text(.kind), member: text(.member), label: text(.label), device: text(.device),
            unit: text(.unit), weeklyBudgetUsd: (try? container.decodeIfPresent(Int.self, forKey: .weeklyBudgetUsd)).flatMap { $0 },
            team: text(.team), epic: text(.epic), kpi: text(.kpi), replaces: text(.replaces), value: text(.value), by: text(.by),
            custody: texts(.custody), changes: texts(.changes),
            newKpi: (try? container.decodeIfPresent(HeldNewKpi.self, forKey: .newKpi)).flatMap { $0 }
        )
    }
}

/// The KPI a held `addKpi` asks for, as far as an app says it: its name, what it is measured in and which way is better.
public struct HeldNewKpi: Decodable, Equatable, Sendable {
    public let label: String
    /// `money`, `percent`, `count`, `ratio` or `seconds`, as the node wrote it.
    public let unit: String?
    /// The currency's code, for `money`.
    public let currency: String?
    /// `higher` or `lower`.
    public let goodWhen: String?

    public init(label: String, unit: String? = nil, currency: String? = nil, goodWhen: String? = nil) {
        self.label = label
        self.unit = unit
        self.currency = currency
        self.goodWhen = goodWhen
    }

    private enum Keys: String, CodingKey { case label, unit, currency, goodWhen }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        guard let label = container.heldText(.label) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "A new KPI has no name."))
        }
        self.init(label: label, unit: container.heldText(.unit), currency: container.heldText(.currency), goodWhen: container.heldText(.goodWhen))
    }
}

private extension KeyedDecodingContainer {
    /// A text of a held change, with its hidden characters as `?`; none when it is left out, empty or not a text.
    func heldText(_ key: Key) -> String? {
        (try? decodeIfPresent(String.self, forKey: key)).flatMap { $0 }.flatMap { $0.isEmpty ? nil : NodeLabel.shown($0) }
    }
}

extension Me {
    /// The held changes of `rootChanges`, as the list's own entries: an entry that is not one is left out, and a list that is not
    /// a list is none, so that the owner's account still reads when the node words this part differently.
    static func rootChanges(in container: KeyedDecodingContainer<Keys>) -> [RootChangeRef] {
        struct Entry: Decodable {
            let value: RootChangeRef?
            init(from decoder: any Decoder) { value = try? RootChangeRef(from: decoder) }
        }
        let entries = (try? container.decodeIfPresent([Entry].self, forKey: .rootChanges)) ?? nil
        return entries?.compactMap(\.value) ?? []
    }
}
