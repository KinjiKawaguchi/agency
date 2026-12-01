import AgencyAPI
import AgencyModel
import AgencyUI
import SwiftUI

/// The screen of a tab, the same on every platform.
struct ShellScreen: View {
    let tab: AppTab
    let model: ShellModel
    let session: NativeSession

    var body: some View {
        switch tab {
        case .desk:
            DeskScreen(
                store: session.desk, pairing: session.pairing, notice: model.notice, openItemID: Bindable(model.router).openItemID,
                scope: Bindable(model.router).deskScope, onSignInAgain: signInAgain, onSettings: { model.showsSettings = true }
            )
        case .overview:
            OverviewScreen(store: session.overview, onOpenDesk: { model.router.tab = .desk }, onSignInAgain: signInAgain)
        case .organization:
            OrganizationScreen(
                orgChart: session.orgChart, people: session.people, tickets: session.tickets, talk: talkKit, page: Bindable(model.router).organizationPage,
                openConversation: Bindable(model.router).openConversation,
                onOpenDesk: { model.router.tab = .desk }, onOpenTeamDesk: { model.router.openDesk(on: $0) },
                onOpenOrgResults: { model.router.openResults(of: $0) }, onSignInAgain: signInAgain
            )
        case .results:
            ResultsScreen(
                costs: session.costs, evaluation: session.evaluation, outcomes: session.outcomes, orgToOpen: Bindable(model.router).resultsOrg,
                onSignInAgain: signInAgain
            )
        }
    }

    /// The talk with agents: the list the node gave, the kept messages, and how a conversation is made with this phone's key.
    private var talkKit: TalkKit {
        let (client, outbox, signer, drafts) = (session.client, session.messageOutbox, session.messageSigner, session.talkDrafts)
        return TalkKit(
            store: session.talk, outbox: outbox, deviceCustody: signer?.custody, voice: VoiceKit(input: PlatformSpeechInput.shared, preferences: SpeechPreferencesDefaults())
        ) { agent in
            ConversationStore(
                org: agent.org, team: agent.team, talkWith: agent.talkWith, agentLabel: agent.label, source: client, outbox: outbox, signer: signer,
                drafts: drafts
            )
        }
    }

    private func signInAgain() {
        Task { await session.signInAgain() }
    }
}
