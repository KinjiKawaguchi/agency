#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The box to comment at the foot of a request's drawer: the place of the page the words are about, the note, and the button that sends it without deciding. A decision with a comment is made in
/// the menu of Decide; here is only talking, so that the two are not mixed in one box. It is there only for the owner's own request that has options (one with none is replied to in the menu).
struct PageCommentComposer: View {
    let item: DeskItem
    let draft: DeskDraft
    let isDeviceReady: Bool
    let isHeld: Bool
    let pageReport: PageReport
    let onText: @MainActor @Sendable (String) -> Void
    let onPlace: (PagePlace?) -> Void
    let onComment: () -> Void
    /// The voice that writes the note of the open request, the same as the box to decide has: `nil` where the app offers no voice, and the note then has no mic.
    @Environment(\.noteVoice) private var voice

    private var controls: ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: false, isDeviceReady: isDeviceReady, isHeld: isHeld)
    }

    /// Whether the owner can write here at all.
    static func isAvailable(for item: DeskItem) -> Bool {
        item.isMine && item.isAnswerableHere && !item.request.options.isEmpty
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.InboxItem.commentLabel(from: item.drafterName)).font(.footnote).foregroundStyle(.secondary).wrapping()
            PlacePickerView(report: pageReport, place: draft.place, isEnabled: controls.canPick, onPlace: onPlace)
            HStack(alignment: .bottom, spacing: 4) {
                NoteField(text: draft.text, isEnabled: controls.canPick, onText: onText)
                if let voice { VoiceMicButton(voice: voice).disabled(!controls.canPick) }
            }
            if let voice { VoiceControls(voice: voice) }
            if controls.overLimit > 0 {
                Text(Ja.InboxItem.commentOverLimit(controls.overLimit)).font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            Button(action: onComment) {
                Text(Ja.InboxItem.comment).font(.headline).frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(!controls.canComment)
            .sendsWithCommandReturn(true, label: Ja.InboxItem.comment)
        }
        .padding(Theme.gutter)
    }
}
#endif
