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
    var choosesFirst = false

    var body: some View {
        if !item.isMine {
            Text(item.deciderName.map(Ja.Inbox.othersWaiting) ?? Ja.Inbox.othersWaitingUnnamed)
                .font(.subheadline).foregroundStyle(.secondary).wrapping().card()
        } else if !item.isAnswerableHere {
            Text(Ja.Paper.cannotAnswerHere).font(.subheadline).foregroundStyle(.secondary).wrapping().card()
        } else {
            DecideBox(
                item: item, draft: draft, status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isStatic: isStatic, isHeld: isHeld,
                onText: onText, onPick: onPick, onDecide: onDecide, onComment: onComment, pageReport: pageReport, onPlace: onPlace, choosesFirst: choosesFirst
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
    /// The options come first: the page's recommendation is the mark on its option only, the comment and the button to decide open once an option is chosen, and commenting without
    /// deciding is not here (a request with a page has it in the drawer of its thread). A request with no options keeps its box to reply.
    var choosesFirst = false

    @Environment(\.keyProtection) private var protection
    @Environment(\.noteVoice) private var voice
    @Environment(\.isBehindSheet) private var isBehindSheet

    private var request: Request { item.request }
    private var hasOptions: Bool { !request.options.isEmpty }
    private var controls: ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: status == .sending, isDeviceReady: isDeviceReady, isHeld: isHeld)
    }

    var body: some View {
        content.haptic(trigger: draft.optionKey) { HapticMoment.picked(from: $0, to: $1) }
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if hasOptions {
                let pageRecommends = pageReport.recommended(among: request.options)
                if let pageRecommends, !choosesFirst {
                    Text(Ja.InboxItem.pageRecommends(item.drafterName, option: pageRecommends.text)).font(.footnote).foregroundStyle(.secondary).wrapping()
                }
                VStack(spacing: Theme.spacing) {
                    ForEach(Array(request.options.enumerated()), id: \.element.key) { index, option in
                        OptionCard(
                            option: option, isPicked: draft.optionKey == option.key, isEnabled: controls.canPick, isPageRecommended: option.key == pageRecommends?.key,
                            key: DeskKeys.pickKey(at: index)
                        ) {
                            onPick(option.key)
                        }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.InboxItem.options)
            }
            if showsWriting { writing }
            statusLine
            Label(Ja.Key.confirmSend(protection), systemImage: Ja.Key.symbol(protection)).font(.caption).foregroundStyle(.secondary).wrapping()
        }
        .card()
    }

    private var placePicker: some View {
        PlacePickerView(report: pageReport, place: draft.place, isEnabled: controls.canPick, onPlace: onPlace)
    }

    private var note: some View {
        NoteField(text: draft.text, isStatic: isStatic, isEnabled: controls.canPick, onText: onText)
    }

    /// The comment box and the buttons: always, unless the options come first, and then once an option is chosen (or when there are no options).
    private var showsWriting: Bool { controls.showsWriting(choosesFirst: choosesFirst) }

    @ViewBuilder
    private var writing: some View {
        Text(hasOptions ? (choosesFirst ? Ja.InboxItem.decisionComment : Ja.InboxItem.commentLabel(from: item.drafterName)) : Ja.InboxItem.replyLabel)
            .font(.footnote).foregroundStyle(.secondary).wrapping()
        if !choosesFirst { placePicker }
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
        if controls.showsComment && !choosesFirst { commentButton }
        if hasOptions && request.kind != .question && draft.optionKey == nil {
            Text(Ja.InboxItem.needOption).font(.footnote).foregroundStyle(.secondary).wrapping()
        }
    }

    private var decideButton: some View {
        Button(action: onDecide) {
            Text(controls.decideLabel).font(.headline).multilineTextAlignment(.center).lineLimit(6).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .controlSize(.large)
        .disabled(!controls.canDecide)
        .sendsWithCommandReturn(controls.returnSends == .decide && DeskKeys.bindsSendKey(isBehindSheet: isBehindSheet), label: controls.decideLabel)
    }

    private var commentButton: some View {
        Button(action: onComment) {
            Text(Ja.InboxItem.comment).font(.headline).multilineTextAlignment(.center).lineLimit(3).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .controlSize(.large)
        .disabled(!controls.canComment)
        .sendsWithCommandReturn(controls.returnSends == .comment && DeskKeys.bindsSendKey(isBehindSheet: isBehindSheet), label: Ja.InboxItem.comment)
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

extension View {
    /// The key (1 to 9) picks the option, as a button of the box does, where the platform has a keyboard; none while a text field has the focus, where it is the text.
    @ViewBuilder
    func pickedByKey(_ key: Character?, label: String, isBound: Bool) -> some View {
        if let key, isBound {
            keyboardShortcut(KeyEquivalent(key), modifiers: []).help(Ja.InboxItem.withKey(label, key: String(key)))
        } else {
            self
        }
    }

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
