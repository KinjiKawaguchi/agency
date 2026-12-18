#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI

/// Where the box to decide ends, in the space of the screen that scrolls it: the screen shows the bar to decide while the box is out of sight.
struct DecideBoxBottomKey: PreferenceKey {
    static let defaultValue: CGFloat? = nil
    static func reduce(value: inout CGFloat?, nextValue: () -> CGFloat?) { value = nextValue() ?? value }
}

/// What stands where the owner answers: the box to decide, or why there is none (the request is someone else's, or of a kind this app cannot answer).
struct AnswerSlot: View {
    let item: DeskItem
    let draft: DeskDraft
    let status: ReplyStatus
    var isDeviceReady = true
    var isDeviceChecked = true
    var isStatic = false
    /// The explanation is not the one the owner was shown: the buttons that send wait until they have read it.
    var isHeld = false
    let onText: @MainActor @Sendable (String) -> Void
    let onPick: (String) -> Void
    let onDecide: () -> Void
    let onComment: () -> Void
    /// What the drawn page told of itself, and where the owner's choice of one of its places goes.
    var pageReport = PageReport()
    var onPlace: (PagePlace?) -> Void = { _ in }

    var body: some View {
        if !item.isMine {
            Text(item.deciderName.map(Ja.Inbox.othersWaiting) ?? Ja.Inbox.othersWaitingUnnamed)
                .font(.subheadline).foregroundStyle(.secondary).wrapping().card()
        } else if !item.isAnswerableHere {
            Text(Ja.Paper.cannotAnswerHere).font(.subheadline).foregroundStyle(.secondary).wrapping().card()
        } else {
            DecideBox(
                item: item, draft: draft, status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isStatic: isStatic, isHeld: isHeld,
                onText: onText, onPick: onPick, onDecide: onDecide, onComment: onComment, pageReport: pageReport, onPlace: onPlace
            )
        }
    }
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
    /// The explanation is not the one the owner was shown: the buttons that send wait until they have read it.
    var isHeld = false
    let onText: @MainActor @Sendable (String) -> Void
    let onPick: (String) -> Void
    let onDecide: () -> Void
    let onComment: () -> Void
    /// What the drawn page told of itself (docs/protocol.md, "Places and the page's recommendation"): its places, for the place the words are about, and the option it recommends.
    var pageReport = PageReport()
    var onPlace: (PagePlace?) -> Void = { _ in }

    @Environment(\.keyProtection) private var protection
    @Environment(\.noteVoice) private var voice

    private var request: Request { item.request }
    private var hasOptions: Bool { !request.options.isEmpty }
    private var controls: ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: status == .sending, isDeviceReady: isDeviceReady, isHeld: isHeld)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if hasOptions {
                let pageRecommends = pageReport.recommended(among: request.options)
                if let pageRecommends {
                    Text(Ja.InboxItem.pageRecommends(item.drafterName, option: pageRecommends.text)).font(.footnote).foregroundStyle(.secondary).wrapping()
                }
                VStack(spacing: Theme.spacing) {
                    ForEach(request.options, id: \.key) { option in
                        OptionCard(option: option, isPicked: draft.optionKey == option.key, isEnabled: controls.canPick, isPageRecommended: option.key == pageRecommends?.key) {
                            onPick(option.key)
                        }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.InboxItem.options)
            }
            Text(hasOptions ? Ja.InboxItem.commentLabel(from: item.drafterName) : Ja.InboxItem.replyLabel)
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            placePicker
            HStack(alignment: .bottom, spacing: 4) {
                note
                if let voice, !isStatic { VoiceMicButton(voice: voice).disabled(!controls.canPick) }
            }
            if let voice, !isStatic { VoiceControls(voice: voice) }
            if controls.overLimit > 0 {
                Text(Ja.InboxItem.commentOverLimit(controls.overLimit)).font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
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

    /// The place of the page the words are about: the whole request, or one of the places the relay listed. A chosen place the page no longer lists stays chosen and is shown.
    @ViewBuilder
    private var placePicker: some View {
        let places = pageReport.places ?? []
        if !places.isEmpty || draft.place != nil {
            let chosen = draft.place.map { NodeLabel.shown($0.heading) } ?? Ja.InboxItem.wholeRequest
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.InboxItem.placeLabel).font(.footnote).foregroundStyle(.secondary).wrapping()
                Menu {
                    Button(Ja.InboxItem.wholeRequest) { onPlace(nil) }
                    ForEach(places, id: \.id) { place in
                        Button(NodeLabel.shown(place.heading)) { onPlace(place) }
                    }
                } label: {
                    Text(chosen).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                }
                .disabled(!controls.canPick)
                .accessibilityLabel(Ja.InboxItem.placeLabel)
                .accessibilityValue(chosen)
            }
        }
    }

    @ViewBuilder
    private var note: some View {
        if isStatic {
            Text(draft.text.isEmpty ? " " : draft.text)
                .font(.body).lineLimit(10).wrapping().padding(Theme.spacing)
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
        } else {
            TextField("", text: Binding(get: { draft.text }, set: { onText($0) }), axis: .vertical)
                .lineLimit(3...10)
                .disabled(!controls.canPick)
                .padding(Theme.spacing)
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
        }
    }

    private var decideButton: some View {
        Button(action: onDecide) {
            Text(controls.decideLabel).font(.headline).multilineTextAlignment(.center).lineLimit(6).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .controlSize(.large)
        .disabled(!controls.canDecide)
        .sendsWithCommandReturn(controls.returnSends == .decide, label: controls.decideLabel)
    }

    private var commentButton: some View {
        Button(action: onComment) {
            Text(Ja.InboxItem.comment).font(.headline).multilineTextAlignment(.center).lineLimit(3).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .controlSize(.large)
        .disabled(!controls.canComment)
        .sendsWithCommandReturn(controls.returnSends == .comment, label: Ja.InboxItem.comment)
    }

    @ViewBuilder
    private var statusLine: some View {
        switch status {
        case .idle:
            EmptyView()
        case .sending:
            // The owner is confirming with Face ID: nothing is said, and nothing is covered.
            EmptyView()
        case .failed(let reason):
            Label(Ja.Paper.sendFailed(reason), systemImage: "exclamationmark.triangle.fill")
                .font(.footnote).foregroundStyle(Theme.danger).wrapping()
        }
    }
}

private extension View {
    /// Command-Return presses the button when it is the one the key sends (on a Mac, and on an iPad with a keyboard), and its help says so. A disabled button takes no
    /// key, so nothing is sent while the words are empty or over the limit; a plain Return stays a line feed in the note, and is the Return that confirms a Japanese conversion.
    @ViewBuilder
    func sendsWithCommandReturn(_ isSent: Bool, label: String) -> some View {
        if isSent {
            keyboardShortcut(.return, modifiers: .command).help(Ja.InboxItem.withSendKey(label))
        } else {
            self
        }
    }
}
#endif
