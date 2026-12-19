#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The words to write to an agent: a field of several lines, a mic and a send icon, and a count against the limit once the words come near it. A line feed is typed with Return and the
/// message is sent with Command-Return (or the button), so that the Return that confirms a Japanese conversion never sends. The words are checked
/// as the node checks them before anything is signed, and a refusal is told in words under the field.
struct Composer: View {
    @Bindable var store: ConversationStore
    let access: TalkAccess
    /// Speaking into the field; `nil` offers no voice button. The words it hears go into the field to be read, and are sent with the button as typed words are.
    var voice: VoiceInputStore?
    /// Whether the field has the keyboard: the screen sets it to `false` to take the keyboard away (a drag of the list, a tap outside the composer), and it is `true` while the
    /// person writes. What is written is the store's draft and is not touched by either.
    @Binding var isFieldFocused: Bool
    @FocusState private var isFocused: Bool
    /// Whether the field had the keyboard when the send was pressed: the field waits while the words are signed, which takes its focus, and it gets it back after.
    @State private var focusAcrossSigning = ComposerFocus()
    /// The field's tallest size and the room the placeholder keeps from its edges grow with the text, so that at large sizes the field still shows several lines.
    @ScaledMetric(relativeTo: .body) private var tallestField: CGFloat = 120
    @ScaledMetric(relativeTo: .body) private var placeholderInsetAcross: CGFloat = 9
    @ScaledMetric(relativeTo: .body) private var placeholderInsetDown: CGFloat = 12

    init(store: ConversationStore, access: TalkAccess, voice: VoiceInputStore? = nil, isFieldFocused: Binding<Bool> = .constant(false)) {
        self.store = store
        self.access = access
        self.voice = voice
        _isFieldFocused = isFieldFocused
    }

    var body: some View {
        if let words = access.words {
            Text(words).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
        } else {
            VStack(alignment: .leading, spacing: 6) {
                if let failure = store.sendFailure { Text(failure).font(.footnote).foregroundStyle(Theme.danger).wrapping().transition(.opacity) }
                if let words = store.textProblem?.composerWords { Text(words).font(.footnote).foregroundStyle(Theme.danger).wrapping().transition(.opacity) }
                HStack(alignment: .bottom, spacing: 4) {
                    field
                    if let voice { VoiceMicButton(voice: voice) }
                    sendButton
                }
                if let voice { VoiceControls(voice: voice) }
                if store.isNearCharacterLimit { count }
            }
            .padding(Theme.gutter)
            .haptic(trigger: store.sendFailure) { HapticMoment.failureAppeared(from: $0, to: $1) }
            .moves(with: [store.sendFailure, store.textProblem?.composerWords])
        }
    }

    private var isListening: Bool { voice.map(\.isListening) == true }

    private var field: some View {
        TextEditor(text: $store.draft)
            .font(.body)
            .frame(minHeight: 44, maxHeight: tallestField)
            .scrollContentBackground(.hidden)
            // What is typed while Face ID is asked would be cleared with the words that were signed: the field waits, as the button does.
            .disabled(store.isSigning)
            .padding(4)
            // The editor's own surface is square: it is cut to the panel's corner, so that no corner of it stands outside the curve.
            .clipShape(RoundedRectangle(cornerRadius: Theme.panelCorner))
            .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
            // While the voice listens the field's outline says so, in the colour of the mic: the field is where the words that are heard go.
            .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(isListening ? Theme.danger : Theme.hairline, lineWidth: isListening ? 2 : 1))
            .overlay(alignment: .topLeading) {
                if store.draft.isEmpty {
                    Text(Ja.Talk.Composer.placeholder(store.label)).font(.body).foregroundStyle(.secondary).padding(.horizontal, placeholderInsetAcross).padding(.vertical, placeholderInsetDown)
                        .allowsHitTesting(false)
                }
            }
            .accessibilityLabel(Ja.Talk.Composer.field(store.label))
            .focused($isFocused)
            .onChange(of: isFocused) { _, focused in isFieldFocused = focused }
            .onChange(of: isFieldFocused) { _, focused in isFocused = focused }
            .onChange(of: store.isSigning) { _, signing in
                if focusAcrossSigning.refocuses(isSigning: signing) { isFocused = true }
                focusAcrossSigning = focusAcrossSigning.after(isSigning: signing)
            }
    }

    /// How many characters are written against the limit: said only near it, where it is something to act on.
    private var count: some View {
        Text("\(JaFormat.integer(store.characterCount)) / \(JaFormat.integer(ConversationStore.characterLimit)) \(Ja.Talk.Composer.characters)")
            .font(.caption).foregroundStyle(store.characterCount > ConversationStore.characterLimit ? Theme.danger : .secondary)
    }

    private var sendButton: some View {
        Button {
            focusAcrossSigning = .sending(fieldFocused: isFocused)
            Task { await store.send() }
        } label: {
            Group {
                if store.isSigning { ProgressView() } else { Icon(.send) }
            }
            .frame(width: 44, height: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(store.canSend ? Color.accentColor : Color.secondary)
        .disabled(!store.canSend)
        .keyboardShortcut(.return, modifiers: .command)
        .accessibilityLabel(Ja.Talk.Composer.send)
        .help(Ja.Talk.Composer.send)
    }
}
#endif
