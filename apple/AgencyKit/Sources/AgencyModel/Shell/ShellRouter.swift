import AgencyKit
import Foundation
import Observation

/// Which screen is open, and where a banner or a tapped notification leads. Every shell (the iPhone's tab
/// bar, the Mac's sidebar) shows this and changes it; none decides where things lead on its own.
@MainActor
@Observable
public final class ShellRouter {
    public var tab: AppTab = .desk {
        // A screen the viewer does not have is not opened: a banner or a notification that leads there leads to the desk.
        didSet {
            if !availableTabs.contains(tab) { tab = .desk }
            // A tapped reply that is waiting for the standing ends when the viewer, or a banner, goes to a screen meanwhile: a late answer does not take the app back.
            endWaitingTap()
            // The desk shows only one team until the person goes to another screen, as the web's address drops it (`/desk` has no `team`).
            if tab != .desk { deskScope = nil }
        }
    }

    /// The row that is open in the settings entry. The devices are the row 署名に使うブラウザとアプリ, which a banner or a tapped notification opens.
    public var settings: SettingsOpen?

    /// What the node says the viewer is: a member it hosts has the desk only.
    public var standing: Standing {
        didSet { settleStanding() }
    }

    /// The entries of the tab bar, the rail and the sidebar.
    public var availableTabs: [AppTab] { AppTab.tabs(for: standing) }
    public var organizationPage: OrganizationPage = .orgChart
    /// The team the desk is asked to show only, until the person clears it or goes to another screen. The desk says whether the account has it.
    public var deskScope: TeamScope?
    /// The org the evaluation is asked to open on, until the results screen has taken it. The screen says whether the account has it.
    public var resultsOrg: String?
    /// The unit of an org's tree a link names, until the page of units has taken it. The page says whether the account has it.
    public var unitToOpen: UnitRoute?
    /// The desk item to open on the desk (`<org>:<team>:<request>`), until the desk has taken it.
    public var openItemID: String? {
        // A request to open is a request of any team: the desk shows it among all.
        didSet { if openItemID != nil { deskScope = nil } }
    }
    /// The conversation with an AI agent a tapped reply names, until the organization screen has taken it.
    public var openConversation: ConversationRoute?

    /// - Parameter standing: what the node says the viewer is; until it has said, the owner's screens are not offered.
    public init(standing: Standing = .loading) {
        self.standing = standing
    }

    /// The kinds of news the open screen shows by itself, so they make no banner: the devices row of the settings lists a
    /// device that asks to be added.
    public var suppressedNewsKinds: Set<EventKind> {
        tab == .settings && settings?.row == .devices ? [.device] : []
    }

    /// The settings entry, on the list or on the row it was last open on. Going to it ends a tapped reply that waits for the standing, as going to a screen does.
    public func openSettings() {
        settings = settings ?? SettingsOpen()
        tab = .settings
    }

    /// The settings entry, on one row (a banner or a tapped notification leads there).
    public func openSettings(row: SettingsRow) {
        settings = SettingsOpen(row: row)
        tab = .settings
    }

    /// The settings are left: the row that was open is forgotten and the inbox is shown, for a home node that is switched or left.
    public func closeSettings() {
        settings = nil
        if tab == .settings { tab = .desk }
    }

    /// The desk, on one team (a link on the heading of a team of the chart).
    public func openDesk(on scope: TeamScope) {
        tab = .desk
        deskScope = scope
    }

    /// The results page of the organization entry, on the evaluation of one org (a link on the heading of a team of the chart).
    public func openResults(of org: String) {
        // A viewer who does not have the organization is taken to the desk, and no org is kept for a screen that will not ask for it.
        guard availableTabs.contains(.organization) else {
            tab = .desk
            return
        }
        organizationPage = .results
        tab = .organization
        resultsOrg = org
    }

    /// The page of units of the organization entry, on one unit of an org (the link 組織で見る of a conversation: the unit of a team has the team's id).
    public func openUnit(org: String, unit: String) {
        // A viewer who does not have the organization is taken to the desk, and no unit is kept for a screen that will not ask for it.
        guard availableTabs.contains(.organization) else {
            tab = .desk
            return
        }
        organizationPage = .units
        tab = .organization
        unitToOpen = UnitRoute(org: org, unit: unit)
    }

    /// Shows every team on the desk again.
    public func clearDeskScope() {
        deskScope = nil
    }

    /// A banner was tapped.
    public func open(_ banner: NewsBanner) {
        switch banner.destination {
        case .desk(let itemID):
            tab = .desk
            openItemID = itemID
        case .people:
            organizationPage = .people
            tab = .organization
        case .devices:
            openSettings(row: .devices)
        }
    }

    /// A notification was tapped.
    public func open(_ link: NotificationLink) {
        switch link {
        case .request(let request):
            tab = .desk
            openItemID = DeskItem.key(org: request.org, team: request.team, request: request.request)
        case .devices:
            openSettings(row: .devices)
        case .decision, .recovery, .root, .teamNode, .inbox:
            tab = .desk
        case .reply(let org, let team, let talkWith):
            openTalk(conversation: ConversationRoute(org: org, team: team, talkWith: talkWith))
        case .replies:
            openTalk(conversation: nil)
        }
    }

    /// The conversation a "Talk to" on a card of the organization names: the talk entry, with that conversation open.
    public func showConversation(_ conversation: ConversationRoute) {
        openTalk(conversation: conversation)
    }

    /// The talk entry, with one conversation open when a tapped reply names it. Until the node has said what the viewer is, the tap waits for it (the talk entry
    /// is not offered yet); a viewer who turns out not to have that entry is taken to the desk, and nothing is kept for a screen that will not ask for it.
    private func openTalk(conversation: ConversationRoute?) {
        if standing == .loading {
            openConversation = conversation
            isTalkWaiting = true
            return
        }
        guard availableTabs.contains(.talk) else {
            tab = .desk
            return
        }
        openConversation = conversation
        tab = .talk
    }

    /// A tapped reply is waiting for the node to say what the viewer is.
    @ObservationIgnored private var isTalkWaiting = false

    /// The viewer went to a screen while the tap waited: nothing is kept for a screen they did not ask for.
    private func endWaitingTap() {
        guard isTalkWaiting else { return }
        isTalkWaiting = false
        openConversation = nil
    }

    private func settleStanding() {
        if isTalkWaiting, standing != .loading {
            isTalkWaiting = false
            if availableTabs.contains(.talk) {
                tab = .talk
            } else {
                openConversation = nil
                tab = .desk
            }
        }
        if !availableTabs.contains(tab) { tab = .desk }
    }
}

/// A conversation with an AI agent, as a notification names it: the org and the team the agent is of, and its route key (`talkWith`).
public struct ConversationRoute: Equatable, Sendable {
    public let org: String
    public let team: String
    public let talkWith: String

    public init(org: String, team: String, talkWith: String) {
        self.org = org
        self.team = team
        self.talkWith = talkWith
    }
}

/// A unit of an org's tree, as a link names it: the org and the unit's id.
public struct UnitRoute: Equatable, Sendable {
    public let org: String
    public let unit: String

    public init(org: String, unit: String) {
        self.org = org
        self.unit = unit
    }
}
