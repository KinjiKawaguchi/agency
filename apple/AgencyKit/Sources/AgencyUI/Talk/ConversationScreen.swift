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
                            store: store, onSendAgain: { id in Task { await store.sendAgain(id) } }, onDiscard: { _ = store.discard($0) }
                        )
                    }
                    .padding(Theme.gutter)
                }
                .onChange(of: store.thread.last?.id) { _, last in
                    if let last { withAnimation { proxy.scrollTo(last, anchor: .bottom) } }
                }
            }
            Divider()
            Composer(store: store, access: access)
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
    private let kit: TalkKit
    private let access: TalkAccess
    private let onSignInAgain: () -> Void

    init(agent: TalkableAgent, kit: TalkKit, onSignInAgain: @escaping () -> Void) {
        _store = State(initialValue: kit.conversation(agent))
        self.kit = kit
        access = TalkAccess.resolve(agent, hasKey: kit.hasKey, deviceCustody: .hardware)
        self.onSignInAgain = onSignInAgain
    }

    var body: some View {
        ConversationScreen(store: store, outbox: kit.outbox, access: access, onSignInAgain: onSignInAgain)
    }
}
#endif
