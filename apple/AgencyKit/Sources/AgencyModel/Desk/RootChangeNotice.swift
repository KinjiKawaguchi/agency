import AgencyAPI
import AgencyProtocol
import Foundation

/// The changes others asked the root key to sign, which wait for the owner, as the desk says them: one item with how many they
/// are, what each changes, and the command that signs them together. The node tells the owner of them in `/api/me`; the
/// item shows them for as long as the node does, and there is none when none waits.
public struct RootChangeNotice: Equatable, Sendable {
    public struct Item: Equatable, Identifiable, Sendable {
        public let id: String
        /// What it changes, in the app's words from its kind and fields, or the node's own words.
        public let what: String
        /// The org's label, or its id when the account does not list the org.
        public let org: String
        /// The org's id: what a desk opened on one team compares with.
        public let orgID: String
        /// `nil` when the node's time cannot be read.
        public let receivedAt: Date?
        /// The least custody of a device that may approve it from an app; `nil` where none may: the root's node takes no approvals, or not of its kind.
        public let leastCustody: Custody?

        init(id: String, what: String, org: String, orgID: String, receivedAt: Date?, leastCustody: Custody? = nil) {
            self.id = id
            self.what = what
            self.org = org
            self.orgID = orgID
            self.receivedAt = receivedAt
            self.leastCustody = leastCustody
        }
    }

    /// The command the owner runs on the root key's node. It is the app's own word, never the node's.
    public static let command = "agency root-sign"

    /// What a device's request says once this device approved it and the root's node holds the change.
    public static var approvedHere: String { Ja.RootChanges.approvedHere(command: command) }

    public let items: [Item]

    /// `nil` when nothing waits, so that nothing is drawn. `names` are what the app has read of the orgs: a name is the id and no present value is said where they have none.
    /// `listsHeldApprovals` is whether the node lists the capability `heldApprovals`.
    public init?(me: Me, names: HeldChangeNames = .none, listsHeldApprovals: Bool = false) {
        // The node says it takes approvals in `/api/me` or by the capability. A member it hosts is offered none: `/api/about` is theirs to read too.
        let offersApprovals = me.guest == nil && (me.takesApprovals || listsHeldApprovals)
        let items = me.rootChanges.compactMap { change in
            Self.words(of: change, names: names).map { Item(
                id: change.id, what: $0, org: Self.label(of: change.org, in: me.orgs), orgID: change.org, receivedAt: Timestamp.date(from: change.receivedAt),
                leastCustody: offersApprovals ? HeldApprovalRules.leastCustody(for: change) : nil
            ) }
        }
        guard !items.isEmpty else { return nil }
        self.items = items
    }

    public var title: String { Ja.RootChanges.title(count: items.count) }

    /// One line for each change.
    public func lines(now: Date) -> [String] {
        items.map { item in
            guard let receivedAt = item.receivedAt else { return Ja.RootChanges.itemWithoutTime(item.what, org: item.org) }
            return Ja.RootChanges.item(item.what, org: item.org, when: Ago.text(from: receivedAt, now: now))
        }
    }

    /// The sentence that gives the command, in the parts around it, so that a screen can set the command apart.
    public var signTogether: (before: String, command: String, after: String) {
        (Ja.RootChanges.signTogetherBefore, Self.command, Ja.RootChanges.signTogetherAfter)
    }

    /// The app's words for a kind it knows, from the fields that kind needs; the node's `what` for any other kind or when a field is missing; none when the node gave neither.
    /// A name (a unit, a team, a KPI) is said as the org gives it, or by its id; the present value of a target or a budget only when the org holds it.
    static func words(of change: RootChangeRef, names: HeldChangeNames = .none) -> String? {
        switch (change.kind, change.member, change.label, change.device) {
        case ("addMember", let member?, let label?, _): return Ja.RootChanges.addMember(label: label, member: member)
        case ("addDevice", let member?, let label?, _): return Ja.RootChanges.addDevice(label: label, member: member)
        case ("removeDevice", let member?, _, let device?): return Ja.RootChanges.removeDevice(device: device, member: member)
        case ("renameDevice", let member?, let label?, let device?): return Ja.RootChanges.renameDevice(device: device, label: label, member: member)
        default: return heldWords(of: change, names: names) ?? change.what
        }
    }

    /// The kinds beyond the four that name a member or a device; none when the kind is not one of them, or lacks a field its sentence needs.
    private static func heldWords(of change: RootChangeRef, names: HeldChangeNames) -> String? {
        let org = change.org
        let team = change.team.map { names.team(org, $0) ?? $0 }
        let unit = change.unit.map { names.unit(org, $0) ?? $0 }
        func kpi(_ id: String) -> String { names.kpi(org, id) ?? id }
        switch change.kind {
        case "addKpi":
            guard let new = change.newKpi, let counted = measure(of: new), let better = direction(of: new) else { return nil }
            return Ja.RootChanges.addKpi(kpi: new.label, unit: counted, better: better)
        case "claimSeat":
            guard let seat = change.member, let label = change.label else { return nil }
            return Ja.RootChanges.claimSeat(seat: seat, label: label)
        case "setAim":
            guard let team, let epic = change.epic, let to = change.kpi else { return nil }
            return change.replaces.map { Ja.RootChanges.changeAim(team: team, epic: epic, from: kpi($0), to: kpi(to)) } ?? Ja.RootChanges.setAim(team: team, epic: epic, kpi: kpi(to))
        case "clearAim":
            guard let team, let epic = change.epic, let id = change.kpi else { return nil }
            return Ja.RootChanges.clearAim(team: team, epic: epic, kpi: kpi(id))
        case "setTarget":
            guard let unit, let id = change.kpi, let value = change.value, let by = change.by, let unitID = change.unit else { return nil }
            guard let current = names.target(org, unit: unitID, kpi: id) else { return Ja.RootChanges.setTarget(unit: unit, kpi: kpi(id), value: value, by: by) }
            return Ja.RootChanges.changeTarget(unit: unit, kpi: kpi(id), currentValue: current.value, currentBy: current.by, value: value, by: by)
        case "clearTarget":
            guard let unit, let id = change.kpi else { return nil }
            return Ja.RootChanges.clearTarget(unit: unit, kpi: kpi(id))
        case "setUnitBudget":
            guard let unit, let unitID = change.unit, let usd = change.weeklyBudgetUsd else { return nil }
            return names.budget(org, unit: unitID).map { Ja.RootChanges.changeUnitBudget(unit: unit, from: $0, to: usd) } ?? Ja.RootChanges.setUnitBudget(unit: unit, usd: usd)
        case "clearUnitBudget":
            // The wire does not carry the amount that is taken away: it is said from what the org holds, and the node's words stand where that cannot be read.
            guard let unit, let unitID = change.unit, let usd = names.budget(org, unit: unitID) else { return nil }
            return Ja.RootChanges.clearUnitBudget(unit: unit, usd: usd)
        case "setTalkCustody":
            guard let team, let custody = change.custody else { return nil }
            if custody.contains("browser") { return Ja.RootChanges.talkWithBrowsers(team: team) }
            return custody.contains("hardware") ? Ja.RootChanges.talkWithHardwareOnly(team: team) : nil
        case "unitChange":
            guard let agent = change.member, let unit, let lines = change.changes else { return nil }
            return Ja.RootChanges.unitChange(agent: agent, unit: unit, changes: lines)
        default:
            return nil
        }
    }

    /// What a new KPI is measured in: money by its currency's code, US dollars by name. None for a unit the app has no word for, and for money with no currency.
    private static func measure(of kpi: HeldNewKpi) -> String? {
        switch kpi.unit {
        case "money": kpi.currency.map { $0 == "USD" ? Ja.RootChanges.kpiUSD : $0 }
        case "percent": Ja.RootChanges.kpiPercent
        case "count": Ja.RootChanges.kpiCount
        case "ratio": Ja.RootChanges.kpiRatio
        case "seconds": Ja.RootChanges.kpiSeconds
        default: nil
        }
    }

    private static func direction(of kpi: HeldNewKpi) -> String? {
        switch kpi.goodWhen {
        case "higher": Ja.RootChanges.kpiHigher
        case "lower": Ja.RootChanges.kpiLower
        default: nil
        }
    }

    private static func label(of org: String, in orgs: [OrgRef]) -> String {
        orgs.first { $0.id == org }?.label ?? org
    }
}
