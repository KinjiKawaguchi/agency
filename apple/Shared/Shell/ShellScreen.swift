import AgencyAPI
import AgencyModel
import AgencyUI
import SwiftUI

/// The screen of an entry, the same on every platform.
struct ShellScreen: View {
    let tab: AppTab
    let model: ShellModel
    let session: NativeSession

    var body: some View {
        switch tab {
        case .desk:
            DeskScreen(
                store: session.desk, pairing: session.pairing, notice: model.notice, openItemID: Bindable(model.router).openItemID,
                scope: Bindable(model.router).deskScope, onSignInAgain: signInAgain
            )
        case .talk:
            TalkScreen(talk: talkKit, openConversation: Bindable(model.router).openConversation, onSignInAgain: signInAgain)
        case .organization:
            OrganizationScreen(
                orgChart: session.orgChart, people: session.people, tickets: session.tickets, outcomes: session.outcomes, talk: talkKit, page: Bindable(model.router).organizationPage,
                unitToOpen: Bindable(model.router).unitToOpen,
                onOpenDesk: { model.router.tab = .desk }, onOpenTeamDesk: { model.router.openDesk(on: $0) },
                onOpenOrgResults: { model.router.openResults(of: $0) }, onOpenConversation: { model.router.showConversation($0) }, onSignInAgain: signInAgain,
                extraPage: { organizationPage($0) }
            )
        case .settings:
            SettingsEntry(
                homeNode: model.homeNode,
                nodes: model.nodes,
                notifications: session.notifications,
                confirmation: session.desk.confirmation,
                widgets: session.widgets.preferences,
                devices: session.devices,
                nodeSpeed: session.evaluation.nodeSpeed,
                voice: session.voice,
                nodeSendsPushKinds: session.nodeSendsPushKinds,
                pushKinds: session.offeredPushKinds,
                onSwitchHomeNode: model.switchHomeNode(to:),
                onStopPush: model.stopPush(at:),
                onChangeHomeNode: model.leave,
                devicesRow: AnyView(DevicesRow(model: model, session: session)),
                open: Binding(get: { model.router.settings ?? SettingsOpen() }, set: { model.router.settings = $0 })
            )
        }
    }

    /// The pages of the organization entry that hold their own stores: the team overview and the results, until each unit's page carries them.
    private func organizationPage(_ page: OrganizationPage) -> AnyView {
        switch page {
        case .overview:
            AnyView(OverviewScreen(store: session.overview, onOpenDesk: { model.router.tab = .desk }, onSignInAgain: signInAgain))
        case .results:
            AnyView(
                ResultsScreen(
                    costs: session.costs, evaluation: session.evaluation, outcomes: session.outcomes, orgToOpen: Bindable(model.router).resultsOrg,
                    onSignInAgain: signInAgain
                )
            )
        case .orgChart, .units, .tickets, .people:
            AnyView(EmptyView())
        }
    }

    /// The talk with agents: the list the node gave, the kept messages, and how a conversation is made with this phone's key.
    private var talkKit: TalkKit {
        let (client, outbox, signer, drafts, readMark) = (session.client, session.messageOutbox, session.messageSigner, session.talkDrafts, session.readMark)
        // The link goes to the page of units, which is offered once the node's chart of some org is written in units.
        let router = model.router
        var seeInOrg: (@MainActor (UnitRoute) -> Void)?
        if session.orgChart.hasUnits { seeInOrg = { router.openUnit(org: $0.org, unit: $0.unit) } }
        return TalkKit(
            store: session.talk, outbox: outbox, deviceCustody: signer?.custody, voice: VoiceKit(input: PlatformSpeechInput.shared, settings: session.voice, openSettings: { [router = model.router] in router.openSettings(row: .voice) }),
            seeInOrg: seeInOrg
        ) { agent in
            ConversationStore(
                org: agent.org, team: agent.team, talkWith: agent.talkWith, agentLabel: agent.label, source: client, outbox: outbox, signer: signer,
                drafts: drafts, readMark: readMark
            )
        }
    }

    private func signInAgain() {
        Task { await session.signInAgain() }
    }
}
