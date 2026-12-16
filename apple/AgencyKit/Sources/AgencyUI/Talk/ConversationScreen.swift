#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// One conversation with an agent: what it holds, the messages kept on this device, and the composer. It asks again soon while a reply is awaited
/// and less often when quiet, sends what is kept and due, and keeps what is on screen when a read fails.
struct ConversationScreen: View {
    let store: ConversationStore
    let outbox: MessageOutbox
    let access: TalkAccess
    /// Speaking into the composer; `nil` offers no voice button.
    var voice: VoiceInputStore?
    /// Shows the unit of the agent's team on the org screen; `nil` offers no link.
    var onSeeInOrg: (() -> Void)?
    /// Goes to the list of agents; `nil` where the list stands beside the conversation.
    var onSeeAgents: (() -> Void)?
    /// What the way to fix a key the team does not take reads and removes this device from; `nil` offers no such way.
    var keyFix: KeyFix?
    /// Told the newest entry the node holds once the end of the conversation has been on the screen: the read mark moves through it. `nil` sends none.
    var onNewestSeen: ((String) -> Void)?
    let onSignInAgain: () -> Void
    /// Whether the composer's field has the keyboard.
    @State private var isComposerFocused = false
    /// Whether the end of the thread is in the visible part of the list now.
    @State private var isEndOnScreen = false
    /// Whether the person asked for less motion: a new entry is then shown without the scroll's animation.
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    /// Whether the way to fix a key the team does not take is open.
    @State private var isFixingKey = false

    var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: Theme.spacing) {
                        if store.needsSignIn {
                            VStack(alignment: .leading, spacing: 8) {
                                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
                            }
                            .card()
                        }
                        ConversationThread(
                            store: store, onSeeInOrg: onSeeInOrg, onSendAgain: { id in Task { await store.sendAgain(id) } }, onDiscard: { _ = store.discard($0) },
                            onWriteAgain: { _ = store.writeAgain($0) }, onSeeAgents: onSeeAgents, onHowToFix: keyFix == nil ? nil : { isFixingKey = true },
                            onToFirst: {
                                store.showAll()
                                // Once the whole thread is drawn, its first entry is the one at the top.
                                Task { @MainActor in if let first = store.thread.first?.id { proxy.scrollTo(first, anchor: .top) } }
                            }
                        )
                        ConversationEnd()
                    }
                    .padding(Theme.gutter)
                }
                .reportsEnd(isOnScreen: $isEndOnScreen)
                .onChange(of: ReadPoint(isEndOnScreen: isEndOnScreen, newest: store.newestHeldEntryID), initial: true) { _, point in
                    if point.isEndOnScreen, let newest = point.newest { onNewestSeen?(newest) }
                }
                // A chat opens at its newest entry.
                .defaultScrollAnchor(.bottom)
                // The keyboard goes away with a drag of the list down, and with a tap on the list (a button in it still takes its own tap). What is written stays.
                .scrollDismissesKeyboard(.interactively)
                .simultaneousGesture(TapGesture().onEnded { isComposerFocused = false })
                // A new entry is followed only when the reader is at the end, or when it is the owner's own: reading older messages keeps its place.
                .onChange(of: store.thread.last?.id) { previous, last in
                    guard let last else { return }
                    switch ThreadFollow.after(previousLast: previous, newLast: store.thread.last, isEndOnScreen: isEndOnScreen, reducesMotion: reducesMotion) {
                    case .stay: break
                    case .jump: proxy.scrollTo(last, anchor: .bottom)
                    case .glide: withAnimation { proxy.scrollTo(last, anchor: .bottom) }
                    }
                }
            }
            Divider()
            // The box stays at the foot with what the node says of a reply above it.
            if let waiting = store.waitingLine {
                Text(waiting).font(.footnote).foregroundStyle(.secondary).wrapping().frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, Theme.gutter).padding(.top, 8)
            }
            Composer(store: store, access: access, voice: voice, isFieldFocused: $isComposerFocused)
        }
        .sheet(isPresented: $isFixingKey) {
            if let keyFix { CustodyFixSheet(store: keyFix.devices, device: store.ownDevice.named, onOpenList: keyFix.openList) { isFixingKey = false } }
        }
        .navigationTitle(Ja.Talk.conversationWith(store.label))
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .task {
            while !Task.isCancelled {
                // What is kept and due is sent before the read, so that the thread says what the node holds after it.
                await outbox.flush()
                await store.refresh()
                try? await Task.sleep(for: .seconds(store.pollInterval))
            }
        }
    }
}

/// Where the reader is: whether the end of the thread is on the screen and the newest entry there is. The read mark moves when both are there, and again for a newer entry.
private struct ReadPoint: Equatable {
    let isEndOnScreen: Bool
    let newest: String?
}

/// Opens a conversation from the list the node gave: made once for the screen, so that what was written and what was read stay while it is open.
struct ConversationHost: View {
    @State private var store: ConversationStore
    @State private var voice: VoiceInputStore?
    private let kit: TalkKit
    private let access: TalkAccess
    private let onSignInAgain: () -> Void
    private let onSeeInOrg: (() -> Void)?
    private let onSeeAgents: (() -> Void)?
    private let keyFix: KeyFix?

    init(agent: TalkableAgent, kit: TalkKit, onSeeAgents: (() -> Void)? = nil, onSignInAgain: @escaping () -> Void) {
        let conversation = kit.conversation(agent)
        // Voice writes the conversation's draft and nothing else: it is given the way to write it, and to ask whether it may listen, and no more.
        let voice = kit.voice.map { kit in
            VoiceInputStore(
                input: kit.input, settings: kit.settings, canListen: { [weak conversation] in conversation?.isSigning == false },
                write: { [weak conversation] words, separator in conversation?.appendDictated(words, separator: separator) }, openSettings: kit.openSettings
            )
        }
        conversation.willSign = { voice?.stopForSending() }
        _store = State(initialValue: conversation)
        _voice = State(initialValue: voice)
        self.kit = kit
        access = TalkAccess.resolve(agent, deviceCustody: kit.deviceCustody)
        self.onSignInAgain = onSignInAgain
        self.onSeeAgents = onSeeAgents
        keyFix = kit.devices.map { KeyFix(devices: $0, openList: kit.openDevices) }
        // The unit of a team has the team's id, as the web's link to it takes it.
        onSeeInOrg = kit.seeInOrg.map { open in { open(UnitRoute(org: agent.org, unit: agent.team)) } }
    }

    var body: some View {
        ConversationScreen(
            store: store, outbox: kit.outbox, access: access, voice: voice, onSeeInOrg: onSeeInOrg, onSeeAgents: onSeeAgents, keyFix: keyFix,
            onNewestSeen: { [talk = kit.store, org = store.org, team = store.team, talkWith = store.talkWith] entry in
                Task { await talk.markRead(org: org, team: team, talkWith: talkWith, through: entry) }
            },
            onSignInAgain: onSignInAgain
        )
    }
}

/// What the way to fix a key the team does not take needs: the person's devices, and the way to their list.
struct KeyFix {
    let devices: DevicesStore
    let openList: (() -> Void)?
}
#endif
