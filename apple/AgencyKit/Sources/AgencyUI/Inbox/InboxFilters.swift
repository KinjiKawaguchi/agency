#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The band over the list: the icon that opens the filters (darker while a place or a drafter narrows the list), the icon that opens the search field, the
/// conditions applied as chips that each take themselves off, and under them how many requests the conditions leave. Nothing but the two icons is drawn
/// while no condition is applied.
struct InboxFilterBand: View {
    @Binding var query: InboxQuery
    /// What is said under the chips while a condition is applied (`InboxList.appliedLine`).
    let line: String
    @Binding var isFilterOpen: Bool
    var isEnabled = true
    /// Draws the words as text, for renderings that cannot draw an editable field.
    var isStatic = false
    @State private var isSearchOpen = false
    @FocusState private var isSearchFocused: Bool
    @Environment(\.typing) private var typing

    private var isFieldShown: Bool { isSearchOpen || !query.text.isEmpty }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            WrappingRow(spacing: 6, lineSpacing: 0) {
                IconButton(name: .filter) { isFilterOpen.toggle() }
                    .foregroundStyle(query.chosenCount > 0 ? Color.primary : Color.secondary)
                    .accessibilityAddTraits(isFilterOpen ? .isSelected : [])
                IconButton(name: .search, action: toggleSearch)
                    .foregroundStyle(query.isSearching ? Color.primary : Color.secondary)
                    .accessibilityAddTraits(isFieldShown ? .isSelected : [])
                ForEach(query.conditions) { condition in chip(condition) }
                if query.conditions.count > 1 {
                    Button(Ja.Inbox.clearAll) { query = InboxQuery() }.font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget)
                }
            }
            .disabled(!isEnabled)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Ja.Inbox.conditionsLabel)
            if isFieldShown { field }
            if query.isActive {
                Text(line).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private func toggleSearch() {
        if isFieldShown {
            if query.text.isEmpty { isSearchOpen = false } else { isSearchFocused = true }
        } else {
            isSearchOpen = true
            isSearchFocused = true
        }
    }

    @ViewBuilder
    private var field: some View {
        Group {
            if isStatic {
                Text(query.text.isEmpty ? Ja.Inbox.searchPlaceholder : query.text)
                    .foregroundStyle(query.text.isEmpty ? .secondary : .primary)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                TextField(Ja.Inbox.searchPlaceholder, text: $query.text).textFieldStyle(.plain).focused($isSearchFocused).reportsTyping(isSearchFocused, to: typing).disabled(!isEnabled)
            }
        }
        .padding(.horizontal, 14)
        .frame(minHeight: 44)
        .background(Theme.card, in: Theme.controlCorner)
        .overlay(Theme.controlCorner.stroke(Theme.hairline))
    }

    private func label(_ condition: InboxCondition) -> String {
        switch condition {
        case .text(let words): Ja.Inbox.quoted(words)
        case .place(let place): place.team.map { Ja.Paper.team(org: place.org, team: $0) } ?? place.org
        case .drafter(let name): name
        }
    }

    private func chip(_ condition: InboxCondition) -> some View {
        Button { query.drop(condition) } label: {
            HStack(spacing: 6) {
                Text(label(condition)).lineLimit(1)
                Icon(.close, size: 14)
            }
            .font(.subheadline)
            .padding(.leading, 14).padding(.trailing, 10)
            .frame(minHeight: 36)
            .background(Color.accentColor.opacity(0.14), in: Theme.controlCorner)
            .foregroundStyle(Color.accentColor)
            // The chip is drawn 36 points high; its touch area is `Theme.minTarget`.
            .frame(minHeight: Theme.minTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Ja.Inbox.drop(label(condition)))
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
                    WrappingRow(lineSpacing: 0) {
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
                    WrappingRow(lineSpacing: 0) {
                        ForEach(drafters, id: \.self) { name in
                            chip(name, isOn: query.drafters.contains(name)) { query.toggle(drafter: name) }
                        }
                    }
                }
            }
        }
        .card()
    }

    private func chip(_ text: String, isOn: Bool, isBold: Bool = false, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(text)
                .font(.subheadline.weight(isBold ? .bold : .regular))
                .lineLimit(1)
                .padding(.horizontal, 12)
                .frame(minHeight: 36)
                .foregroundStyle(isOn ? Color.white : Color.primary)
                .background(isOn ? Color.accentColor : Color.clear, in: Theme.controlCorner)
                .overlay(Theme.controlCorner.stroke(isOn ? Color.accentColor : Theme.hairline))
                // The chip is drawn 36 points high; its touch area is `Theme.minTarget`.
                .frame(minHeight: Theme.minTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
#endif
