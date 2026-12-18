#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI

/// The comments on the page's places, by place: each place's heading (marked when the page as it is now does not have it), then its comments, oldest first. Shown once a post names a place.
struct PlaceCommentsView: View {
    let groups: [PlaceComments]
    let now: Date
    /// Says that there are none yet, when there are none: the drawer's tab has nothing else to show.
    var saysWhenNone = false

    var body: some View {
        if groups.isEmpty {
            if saysWhenNone { Text(Ja.InboxItem.placeCommentsNone).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        } else {
            VStack(alignment: .leading, spacing: 10) {
                Text(Ja.InboxItem.placeComments).font(.headline).accessibilityAddTraits(.isHeader)
                ForEach(groups) { group in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(NodeLabel.shown(group.place.heading)).font(.subheadline.weight(.semibold)).wrapping()
                        if !group.isInPage { Text(Ja.InboxItem.placeNotInPage).font(.caption).foregroundStyle(.secondary).wrapping() }
                        ForEach(group.comments) { comment in
                            VStack(alignment: .leading, spacing: 2) {
                                PostWho(name: comment.who, at: comment.at, now: now)
                                AuthoredText(text: comment.text).font(.body).wrapping()
                            }
                        }
                    }
                }
            }
            .card()
            .accessibilityElement(children: .contain)
        }
    }
}
#endif
