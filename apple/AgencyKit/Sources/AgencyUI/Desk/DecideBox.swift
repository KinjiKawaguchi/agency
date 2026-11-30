#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// Where the box to decide ends, in the space of the screen that scrolls it: the screen shows the bar to decide while the box is out of sight.
struct DecideBoxBottomKey: PreferenceKey {
    static let defaultValue: CGFloat? = nil
    static func reduce(value: inout CGFloat?, nextValue: () -> CGFloat?) { value = nextValue() ?? value }
}

/// The box to decide: the options, the comment field and the buttons. It is drawn above the posts, and again in the sheet the bar opens.
struct DecideBox: View {
    let item: DeskItem
    let draft: DeskDraft
    let status: ReplyStatus
    /// This phone's key is added, so a decision can be signed.
    var isDeviceReady = true
    /// Whether it is known if this phone's key is added: while the check runs, the screen does not say it is not.
    var isDeviceChecked = true
    /// Draws the note as plain text, for renderings that cannot draw an editable field.
    var isStatic = false
    let onText: @MainActor @Sendable (String) -> Void
    let onPick: (String) -> Void
    let onDecide: () -> Void
    let onComment: () -> Void

    @Environment(\.keyProtection) private var protection

    private var request: Request { item.request }
    private var hasOptions: Bool { !request.options.isEmpty }
    private var controls: ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: status == .sending, isDeviceReady: isDeviceReady)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if hasOptions {
                VStack(spacing: Theme.spacing) {
                    ForEach(request.options, id: \.key) { option in
                        OptionCard(option: option, isPicked: draft.optionKey == option.key, isEnabled: controls.canPick) { onPick(option.key) }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.InboxItem.options)
            }
            Text(hasOptions ? Ja.InboxItem.commentLabel(from: item.drafterName) : Ja.InboxItem.replyLabel)
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            note
            if !isDeviceReady && isDeviceChecked {
                Label(Ja.Device.heading, systemImage: "iphone.badge.exclamationmark").font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            decideButton
            if controls.showsComment { commentButton }
            if hasOptions && request.kind != .question && draft.optionKey == nil {
                Text(Ja.InboxItem.needOption).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            statusLine
            Label(Ja.Key.confirmSend(protection), systemImage: Ja.Key.symbol(protection)).font(.caption).foregroundStyle(.secondary).wrapping()
        }
        .card()
    }

    @ViewBuilder
    private var note: some View {
        if isStatic {
            Text(draft.text.isEmpty ? " " : draft.text)
                .font(.body).wrapping().padding(Theme.spacing)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        } else {
            TextField("", text: Binding(get: { draft.text }, set: { onText($0) }), axis: .vertical)
                .lineLimit(3...10)
                .disabled(!controls.canPick)
                .padding(Theme.spacing)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
                .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline))
        }
    }

    private var decideButton: some View {
        Button(action: onDecide) {
            Text(controls.decideLabel).font(.headline).multilineTextAlignment(.center).lineLimit(6).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .controlSize(.large)
        .disabled(!controls.canDecide)
    }

    private var commentButton: some View {
        Button(action: onComment) {
            Text(Ja.InboxItem.comment).font(.headline).multilineTextAlignment(.center).lineLimit(3).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .controlSize(.large)
        .disabled(!controls.canComment)
    }

    @ViewBuilder
    private var statusLine: some View {
        switch status {
        case .idle:
            EmptyView()
        case .sending:
            HStack(spacing: 8) { ProgressView(); Text(Ja.Paper.sending).font(.footnote) }
        case .failed(let reason):
            Label(Ja.Paper.sendFailed(reason), systemImage: "exclamationmark.triangle.fill")
                .font(.footnote).foregroundStyle(Theme.danger).wrapping()
        }
    }
}
#endif
