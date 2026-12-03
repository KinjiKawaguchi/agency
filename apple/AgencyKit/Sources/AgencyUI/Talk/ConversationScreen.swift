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
    let onSignInAgain: () -> Void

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
                            store: store, onSendAgain: { id in Task { await store.sendAgain(id) } }, onDiscard: { _ = store.discard($0) },
                            onToFirst: {
                                store.showAll()
                                // Once the whole thread is drawn, its first entry is the one at the top.
                                Task { @MainActor in if let first = store.thread.first?.id { proxy.scrollTo(first, anchor: .top) } }
                            }
                        )
                    }
                    .padding(Theme.gutter)
                }
                // A chat opens at its newest entry.
                .defaultScrollAnchor(.bottom)
                .onChange(of: store.thread.last?.id) { _, last in
                    if let last { withAnimation { proxy.scrollTo(last, anchor: .bottom) } }
                }
            }
            Divider()
            // The box stays at the foot with what the node says of a reply above it.
            if let waiting = store.waitingLine {
                Text(waiting).font(.footnote).foregroundStyle(.secondary).wrapping().frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, Theme.gutter).padding(.top, 8)
            }
            Composer(store: store, access: access, voice: voice)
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

/// Opens a conversation from the list the node gave: made once for the screen, so that what was written and what was read stay while it is open.
struct ConversationHost: View {
    @State private var store: ConversationStore
    @State private var voice: VoiceInputStore?
    private let kit: TalkKit
    private let access: TalkAccess
    private let onSignInAgain: () -> Void

    init(agent: TalkableAgent, kit: TalkKit, onSignInAgain: @escaping () -> Void) {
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
    }

    var body: some View {
        ConversationScreen(store: store, outbox: kit.outbox, access: access, voice: voice, onSignInAgain: onSignInAgain)
    }
}
#endif
