#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the search says under the head: that it is searching, or why it could not and that the rows below are from before. It keeps its height while words are typed, so the rows
/// do not move when it speaks.
struct TalkSearchLine: View {
    let search: TalkSearchStore
    let typed: String

    var body: some View {
        if let line = search.line(for: typed) {
            VStack(alignment: .leading, spacing: 4) {
                switch line {
                case .searching:
                    Text(Ja.Talk.Head.searching).font(.footnote).foregroundStyle(.secondary).wrapping()
                case .failed(let reason):
                    Text("\(Ja.Talk.Head.searchFailed(reason)) \(Ja.Talk.Head.searchBefore)").font(.footnote).foregroundStyle(Theme.warning).wrapping()
                    Button(Ja.Talk.Head.searchAgain) { Task { await search.retry() } }.font(.footnote)
                case .off, .unsupported, .found:
                    EmptyView()
                }
            }
            .frame(minHeight: 28, alignment: .topLeading)
            .accessibilityElement(children: .combine)
        }
    }
}
#endif
