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
                store: session.desk, pairing: session.pairing, approvals: session.heldApprovals, notice: model.notice, openItemID: Bindable(model.router).openItemID,
                voice: voiceKit, onSignInAgain: signInAgain
            )
            // The link of a request the node filed for a broken rule is the talk's own link to a unit's place on the org screen.
            .seeUnit(talkKit.seeInOrg)
        case .talk:
            TalkScreen(talk: talkKit, openConversation: Bindable(model.router).openConversation, onSignInAgain: signInAgain)
        case .organization:
            OrganizationScreen(
                orgChart: session.orgChart, unitPage: session.unitPage, talk: talkKit,
                unitToOpen: Bindable(model.router).unitToOpen, onOpenConversation: { model.router.showConversation($0) },
                onOpenRequest: { model.router.openRequest($0) }, onOpenInbox: { model.router.openInbox() }, onSignInAgain: signInAgain
            )
        case .settings:
            SettingsEntry(
                homeNode: model.homeNode,
                nodes: model.nodes,
                notifications: session.notifications,
                confirmation: session.desk.confirmation,
                widgets: session.widgets.preferences,
                devices: session.devices,
                nodeSpeed: session.nodeSpeed,
                account: SettingsAccount(session.desk),
                orgPeople: session.orgPeople,
                seatClaims: session.seatClaims,
                recoveryKeys: session.recoveryKeys,
                orgHistory: session.orgHistory,
                pluginsSettings: session.pluginsSettings,
                subscriptions: session.nodeSubscriptions,
                voice: session.voice,
                nodeSendsPushKinds: session.nodeSendsPushKinds,
                pushKinds: session.offeredPushKinds,
                systemNotice: SystemNoticeAccess(
                    authorization: model.push.authorization, onAsk: model.push.acceptPrompt, onOpenSettings: model.push.openSystemSettings),
                onSwitchHomeNode: model.switchHomeNode(to:),
                onStopPush: model.stopPush(at:),
                onChangeHomeNode: model.leave,
                onOpenOrganization: { model.router.openOrganization() },
                devicesRow: AnyView(DevicesRow(model: model, session: session)),
                open: Binding(get: { model.router.settings ?? SettingsOpen() }, set: { model.router.settings = $0 })
            )
        }
    }

    /// Taking words by voice, for the composer of a conversation and for the note of a request: the platform's recognizer and what the owner chose in the voice row.
    private var voiceKit: VoiceKit {
        VoiceKit(input: PlatformSpeechInput.shared, settings: session.voice, openSettings: { [router = model.router] in router.openSettings(row: .voice) })
    }

    /// The talk with agents: the list the node gave, the kept messages, and how a conversation is made with this phone's key.
    private var talkKit: TalkKit {
        let (client, outbox, signer, drafts) = (session.client, session.messageOutbox, session.messageSigner, session.talkDrafts)
        // The link goes to the page of units, which is offered once the node's chart of some org is written in units.
        let router = model.router
        var seeInOrg: (@MainActor (UnitRoute) -> Void)?
        if session.orgChart.hasUnits { seeInOrg = { router.openUnit(org: $0.org, unit: $0.unit) } }
        return TalkKit(
            store: session.talk, outbox: outbox, deviceCustody: signer?.custody, voice: voiceKit,
            seeInOrg: seeInOrg, devices: session.devices, openDevices: { [router = model.router] in router.openSettings(row: .devices) }
        ) { agent in
            ConversationStore(
                org: agent.org, team: agent.team, talkWith: agent.talkWith, agentLabel: agent.label, source: client, outbox: outbox, signer: signer,
                drafts: drafts, ownDevice: .current
            )
        }
    }

    private func signInAgain() {
        Task { await session.signInAgain() }
    }
}
