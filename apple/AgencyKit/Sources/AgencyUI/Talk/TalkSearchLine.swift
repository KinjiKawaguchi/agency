#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the node's search says under the head: that it is searching, or why it could not and that the rows below are from before, with the way to ask again. The line is kept while
/// words are typed, so that the rows do not move when it speaks. A failed search keeps its failure shown and the last list.
struct TalkSearchLine: View {
    let search: TalkSearch

    var body: some View {
        switch search.state {
        case .searching:
            Text(Ja.Talk.Head.searching).font(.footnote).foregroundStyle(.secondary).wrapping()
        case .failed(let reason):
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.Talk.Head.searchFailed(reason)).font(.footnote).foregroundStyle(Theme.danger).wrapping()
                Text(Ja.Talk.Head.searchBefore).font(.footnote).foregroundStyle(.secondary).wrapping()
                Button(Ja.Talk.Head.searchAgain) { search.retry() }.buttonStyle(.bordered).font(.footnote)
            }
        case .off, .unsupported, .found:
            EmptyView()
        }
    }
}
#endif
