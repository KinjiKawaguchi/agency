#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Lays out its views in rows that wrap, as chips do.
struct WrappingRow: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(width: proposal.width ?? .infinity, subviews: subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let placed = arrange(width: bounds.width, subviews: subviews)
        for (subview, origin) in zip(subviews, placed.origins) {
            subview.place(at: CGPoint(x: bounds.minX + origin.x, y: bounds.minY + origin.y), proposal: .unspecified)
        }
    }

    private func arrange(width: CGFloat, subviews: Subviews) -> (size: CGSize, origins: [CGPoint]) {
        var origins: [CGPoint] = []
        var x: CGFloat = 0, y: CGFloat = 0, rowHeight: CGFloat = 0, widest: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(ProposedViewSize(width: width.isFinite ? width : nil, height: nil))
            if x > 0, x + size.width > width { x = 0; y += rowHeight + spacing; rowHeight = 0 }
            origins.append(CGPoint(x: x, y: y))
            x += size.width + spacing
            rowHeight = max(rowHeight, size.height)
            widest = max(widest, x - spacing)
        }
        return (CGSize(width: widest, height: y + rowHeight), origins)
    }
}

/// The search field and the button that opens the filters, with how many places and drafters are chosen.
struct InboxSearchRow: View {
    @Binding var text: String
    let chosenCount: Int
    @Binding var isFilterOpen: Bool
    var isEnabled = true
    /// Draws the words as text, for renderings that cannot draw an editable field.
    var isStatic = false

    var body: some View {
        HStack(spacing: 8) {
            field
                .padding(.horizontal, 14)
                .frame(minHeight: 44)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
                .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline))
            Button { isFilterOpen.toggle() } label: {
                HStack(spacing: 6) {
                    Text(Ja.Inbox.filterButton)
                    if chosenCount > 0 {
                        Text("\(chosenCount)").font(.caption.weight(.semibold).monospacedDigit()).foregroundStyle(.white)
                            .padding(.horizontal, 6).frame(minWidth: 20, minHeight: 20).background(Color.accentColor, in: Capsule())
                    }
                }
                .frame(minHeight: 44)
                .padding(.horizontal, 12)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
            }
            .buttonStyle(.plain)
            .disabled(!isEnabled)
            .accessibilityAddTraits(isFilterOpen ? .isSelected : [])
        }
    }

    @ViewBuilder
    private var field: some View {
        if isStatic {
            Text(text.isEmpty ? Ja.Inbox.searchPlaceholder : text)
                .foregroundStyle(text.isEmpty ? .secondary : .primary)
                .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            TextField(Ja.Inbox.searchPlaceholder, text: $text).textFieldStyle(.plain).disabled(!isEnabled)
        }
    }
}

/// The places and the drafters the owner can narrow by, as chips that switch on and off: an org as a whole, or one of its teams.
struct InboxFilterPanel: View {
    @Binding var query: InboxQuery
    let places: [(org: String, teams: [String])]
    let drafters: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.Inbox.placesLabel).font(.footnote).foregroundStyle(.secondary)
                ForEach(places, id: \.org) { place in
                    WrappingRow {
                        chip(Ja.Inbox.wholeOrg(place.org), isOn: query.places.contains(InboxPlace(org: place.org)), isBold: true) { query.toggle(InboxPlace(org: place.org)) }
                        ForEach(place.teams, id: \.self) { team in
                            chip(team, isOn: query.places.contains(InboxPlace(org: place.org, team: team))) { query.toggle(InboxPlace(org: place.org, team: team)) }
                        }
                    }
                }
            }
            if !drafters.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(Ja.Inbox.draftersLabel).font(.footnote).foregroundStyle(.secondary)
                    WrappingRow {
                        ForEach(drafters, id: \.self) { name in
                            chip(name, isOn: query.drafters.contains(name)) { query.toggle(drafter: name) }
                        }
                    }
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline))
    }

    private func chip(_ text: String, isOn: Bool, isBold: Bool = false, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(text)
                .font(.subheadline.weight(isBold ? .bold : .regular))
                .lineLimit(1)
                .padding(.horizontal, 12)
                .frame(minHeight: 36)
                .foregroundStyle(isOn ? Color.white : Color.primary)
                .background(isOn ? Color.accentColor : Color.clear, in: Capsule())
                .overlay(Capsule().stroke(isOn ? Color.accentColor : Theme.hairline))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The conditions the owner applied, each as a chip that takes it off; "all off" beside them when there are two or more, and below them
/// how many requests the conditions leave. Nothing is drawn when nothing is applied.
struct InboxConditionRow: View {
    let query: InboxQuery
    let matchCount: Int
    let totalCount: Int
    let onDrop: (InboxCondition) -> Void
    let onClear: () -> Void

    var body: some View {
        if query.isActive {
            VStack(alignment: .leading, spacing: 6) {
                WrappingRow(spacing: 6) {
                    ForEach(query.conditions) { condition in chip(condition) }
                    if query.conditions.count > 1 {
                        Button(Ja.Inbox.clearAll, action: onClear).font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: 32)
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.Inbox.conditionsLabel)
                Text(matchCount == 0 ? Ja.Inbox.noMatches : Ja.Inbox.matches(matchCount, of: totalCount)).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private func label(_ condition: InboxCondition) -> String {
        switch condition {
        case .text(let words): Ja.Inbox.quoted(words)
        case .place(let place): place.team.map { Ja.Paper.team(org: place.org, team: $0) } ?? place.org
        case .drafter(let name): name
        }
    }

    private func chip(_ condition: InboxCondition) -> some View {
        Button { onDrop(condition) } label: {
            HStack(spacing: 8) {
                Text(label(condition)).lineLimit(1)
                Image(systemName: "xmark").font(.caption2.weight(.bold)).accessibilityHidden(true)
            }
            .font(.subheadline)
            .padding(.leading, 14).padding(.trailing, 10)
            .frame(minHeight: 36)
            .background(Color.accentColor.opacity(0.14), in: Capsule())
            .foregroundStyle(Color.accentColor)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Ja.Inbox.drop(label(condition)))
    }
}
#endif
