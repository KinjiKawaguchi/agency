#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The choice of what the inbox shows: all, or one group, as underlined tabs (agency#1538): the one shown is underlined, and when the headings do not fit the row scrolls sideways.
struct InboxKindChips: View {
    @Binding var filter: InboxFilter
    var groups = InboxKindGroups.standard
    var isEnabled = true

    private var values: [InboxFilter] { [.all] + groups.map { .group($0.id) } }

    private func title(_ value: InboxFilter) -> String {
        switch value {
        case .all:
            return Ja.Inbox.filterAll
        case .group(let id):
            guard let group = groups.first(where: { $0.id == id }) else { return Ja.Inbox.filterAll }
            return group.heading
        }
    }

    var body: some View {
        UnderlineTabs(items: values, title: title, label: Ja.Inbox.kindsLabel, selection: $filter).disabled(!isEnabled)
    }
}
#endif
