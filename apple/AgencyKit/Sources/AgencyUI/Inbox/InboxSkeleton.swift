#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The inbox before the node has answered: the words the app knows, and a bar where a number, a name, a time or a title will be. The shape of
/// the cards is the shape of the real ones. No number is made up.
struct InboxSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(summary).font(.subheadline).wrapping()
            InboxKindChips(filter: .constant(.all), isEnabled: false)
            ForEach(0..<3, id: \.self) { _ in card }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Inbox.loading)
    }

    /// The sentence with a bar in place of each number.
    private var summary: AttributedString {
        var result = AttributedString(Ja.Inbox.summaryBeforeRequests)
        result += Self.bar
        result += AttributedString(Ja.Inbox.summaryBetween)
        result += Self.bar
        result += AttributedString(Ja.Inbox.summaryAfterWaiting)
        return result
    }

    private static var bar: AttributedString {
        var bar = AttributedString("\u{2002}\u{2002}")
        bar.backgroundColor = Theme.card
        return bar
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("acme / app").font(.caption)
                Spacer(minLength: 0)
                Text("3 日前").font(.caption)
            }
            Text("Placeholder title of a request that wraps onto a second line").font(.headline).lineLimit(2)
            Text("Placeholder drafter and who is waiting").font(.footnote).lineLimit(1)
        }
        .redacted(reason: .placeholder)
        .card()
    }
}
#endif
