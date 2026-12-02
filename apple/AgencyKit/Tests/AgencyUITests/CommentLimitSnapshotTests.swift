#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The box to decide with a note over what the node takes, drawn at phone width. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Comment over the limit renderings", .serialized)
struct CommentLimitSnapshotTests {
    private func box(characters: Int) -> some View {
        let item = UIFixtures.item(Teams.p, in: UIFixtures.team())
        let note = String((0..<characters).map { _ in Character("あ") })
        return DecideBox(
            item: item, draft: DeskDraft(text: note, optionKey: item.request.options[0].key), status: .idle, isStatic: true,
            onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
        )
    }

    @Test("a note over the limit says by how much under the field, and a note at the limit says nothing")
    func overTheLimit() {
        for scheme in [ColorScheme.light, .dark] {
            let over = Snapshot.capture("comment-over-limit", box(characters: CommentLimit.characters + 1_204), scheme: scheme)
            let atLimit = Snapshot.capture("comment-at-limit", box(characters: CommentLimit.characters), scheme: scheme)
            #expect(over.size.width == Snapshot.phoneWidth && atLimit.size.width == Snapshot.phoneWidth, "nothing is wider than the screen (\(scheme))")
            #expect(over.size.height > atLimit.size.height, "the line is drawn only over the limit (\(scheme))")
        }
    }
}
#endif
