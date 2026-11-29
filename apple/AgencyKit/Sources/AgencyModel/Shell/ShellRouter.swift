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
        didSet { if !availableTabs.contains(tab) { tab = .desk } }
    }

    /// What the node says the viewer is: a member it hosts has the desk and the devices only.
    public var standing: Standing {
        didSet { if !availableTabs.contains(tab) { tab = .desk } }
    }

    /// The screens of the tab bar and the sidebar.
    public var availableTabs: [AppTab] { AppTab.tabs(for: standing) }
    public var organizationPage: OrganizationPage = .orgChart
    /// The desk item to open on the desk (`<org>:<team>:<request>`), until the desk has taken it.
    public var openItemID: String?
    /// The conversation with an AI agent a tapped reply names, until the screen of conversations has taken it.
    public var openConversation: ConversationRoute?
    /// A tapped reply that names no conversation asks for the list of conversations, until the screen of conversations has taken it.
    public var isConversationListRequested = false

    /// - Parameter standing: what the node says the viewer is; until it has said, the owner's screens are not offered.
    public init(standing: Standing = .loading) {
        self.standing = standing
    }

    /// The kinds of news the open screen shows by itself, so they make no banner: the devices screen lists a
    /// device that asks to be added.
    public var suppressedNewsKinds: Set<EventKind> {
        tab == .devices ? [.device] : []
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
            tab = .devices
        }
    }

    /// A notification was tapped.
    public func open(_ link: NotificationLink) {
        switch link {
        case .request(let request):
            tab = .desk
            openItemID = DeskItem.key(org: request.org, team: request.team, request: request.request)
        case .devices:
            tab = .devices
        case .decision, .recovery, .root:
            tab = .desk
        case .reply(let org, let team, let talkWith):
            openConversation = ConversationRoute(org: org, team: team, talkWith: talkWith)
        case .replies:
            isConversationListRequested = true
        }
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
