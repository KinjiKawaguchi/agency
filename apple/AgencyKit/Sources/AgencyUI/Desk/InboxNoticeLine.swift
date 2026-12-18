#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The one quiet line over the inbox (`InboxNotice`): small, secondary, with a thin rule at its left like every notice, and no box. It stands on the system's bar material, as the decide bar
/// does, so that the cards that scroll under it do not draw through its words.
struct InboxNoticeLine: View {
    let notice: InboxNotice
    var now = Date()

    var body: some View {
        Text(notice.words(now: now)).font(.footnote).foregroundStyle(.secondary).notice(.secondary)
            .padding(.horizontal, Theme.gutter).padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.bar)
    }
}
#endif
