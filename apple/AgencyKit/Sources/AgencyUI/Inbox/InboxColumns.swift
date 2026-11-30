#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The list on the left and the open request beside it, in the widths of the layout. Each side scrolls by itself, so the list keeps its place while a long
/// request is read.
struct InboxSplit<List: View, Detail: View>: View {
    let layout: InboxLayout
    @ViewBuilder let list: () -> List
    @ViewBuilder let detail: () -> Detail

    var body: some View {
        HStack(spacing: 0) {
            list().frame(width: layout.listColumnWidth).frame(maxHeight: .infinity, alignment: .top)
            Divider()
            detail().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
    }
}

/// The open request in the widest layout: what it says, and the box to decide in a column of its own on the right, which does not scroll away with the posts.
struct InboxDetailColumns<Main: View, Box: View>: View {
    @ViewBuilder let main: () -> Main
    @ViewBuilder let box: () -> Box

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            main().frame(maxWidth: .infinity, alignment: .top)
            Divider()
            box().frame(width: InboxLayout.boxWidth, alignment: .top)
        }
    }
}
#endif
