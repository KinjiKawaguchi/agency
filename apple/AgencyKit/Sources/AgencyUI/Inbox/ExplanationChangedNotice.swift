#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Said when the runtime has replaced the explanation while the owner has the request open: the signature does not cover what the owner read, so the change is shown before
/// they decide, and what sends waits until they say they have read it. It is a plain frame with a dashed line and one button, not an alert of the app: it has no colour, and
/// the new explanation stands below it, already shown.
struct ExplanationChangedNotice: View {
    let onRead: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(Ja.InboxItem.explanationChanged).font(.subheadline).wrapping()
            Button(Ja.InboxItem.explanationChangedRead, action: onRead).buttonStyle(.bordered)
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(style: StrokeStyle(lineWidth: 1.5, dash: [6, 4])).foregroundStyle(.secondary))
        .accessibilityElement(children: .contain)
    }
}
#endif
