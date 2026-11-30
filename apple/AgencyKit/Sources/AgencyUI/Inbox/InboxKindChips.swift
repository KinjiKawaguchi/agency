#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The choice of what the inbox shows: all, or one group. One row of equal buttons; the chosen one is lifted.
struct InboxKindChips: View {
    @Binding var filter: InboxFilter
    var groups = InboxKindGroups.standard
    var isEnabled = true

    var body: some View {
        // One row of equal buttons while the headings fit; at the largest text sizes the buttons wrap, and no heading is cut.
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 2) { buttons(isEqual: true) }
            WrappingRow(spacing: 4) { buttons(isEqual: false) }
        }
        .padding(3)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.Inbox.kindsLabel)
    }

    @ViewBuilder
    private func buttons(isEqual: Bool) -> some View {
        chip(Ja.Inbox.filterAll, .all, isEqual: isEqual)
        ForEach(groups) { chip($0.heading, .group($0.id), isEqual: isEqual) }
    }

    private func chip(_ text: String, _ value: InboxFilter, isEqual: Bool) -> some View {
        let isChosen = filter == value
        return Button { filter = value } label: {
            Text(text)
                .font(.footnote.weight(isChosen ? .bold : .regular))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .padding(.horizontal, 10)
                .frame(maxWidth: isEqual ? .infinity : nil, minHeight: 36)
                .foregroundStyle(isChosen ? Color.primary : Color.secondary)
                .background(isChosen ? AnyShapeStyle(.background) : AnyShapeStyle(Color.clear), in: RoundedRectangle(cornerRadius: 9))
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

#endif
