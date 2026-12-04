#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The one line over the inbox, drawn at phone width in each of its two states and both schemes.
@MainActor
@Suite("The line over the inbox, rendered", .serialized)
struct InboxNoticeSnapshotTests {
    private let now = UIFixtures.now

    @Test("a copy that could not be renewed, and a copy never read, are one quiet line with a rule at its left")
    func lines() throws {
        let since = now.addingTimeInterval(-2 * 3600)
        for scheme in [ColorScheme.light, .dark] {
            let copy = Snapshot.capture("inbox-notice-copy", InboxNoticeLine(notice: .copy(since: since), now: now), scheme: scheme)
            let unread = Snapshot.capture("inbox-notice-unread", InboxNoticeLine(notice: .unread, now: now), scheme: scheme)
            for (name, result) in [("copy", copy), ("unread", unread)] {
                #expect(!result.png.isEmpty, "\(name) was not drawn (\(scheme))")
                #expect(result.size.width == Snapshot.phoneWidth, "\(name) is \(result.size.width) points wide (\(scheme))")
                // The capture adds its own margin of 16 points over and under; a line is about 33 points of it.
                #expect(result.size.height < 80, "\(name) is one line, not a block (\(scheme))")
            }
        }
    }
}
#endif
