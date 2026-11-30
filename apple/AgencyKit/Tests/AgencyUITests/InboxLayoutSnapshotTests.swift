#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The inbox at the widths of an iPad and of a window: one column, a list beside the open request, and three columns with the box to decide on the right.
/// Each test checks that the arrangement is the layout the width says and that nothing is wider than the window, and, when `AGENCY_SNAPSHOT_DIR` is set,
/// leaves a PNG to look at.
@MainActor
@Suite("Inbox layouts", .serialized)
struct InboxLayoutSnapshotTests {
    private let now = UIFixtures.now

    private var team: Team {
        let thread: [[String: Any]] = (0..<8).map { index in
            [
                "from": index.isMultiple(of: 2) ? "owner" : "lead",
                "text": index.isMultiple(of: 2) ? "Question \(index): what happens to the archived projects?" : "Answer \(index): they stay where they are.",
                "at": String(format: "2026-11-24T12:%02d:00Z", 10 + index * 3),
            ]
        }
        return UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-open", kind: "proposal", title: "Choose the export format", context: "The nightly export can be CSV or JSON.", blocks: ["backend"],
                options: [UIFixtures.option("csv", "CSV", recommended: true, detail: "Opens in a spreadsheet."), UIFixtures.option("json", "JSON")], thread: thread
            ),
        ])
    }

    /// The inbox arranged as the screen arranges it for `width`, drawn without a scroll view or a link (a rendering cannot draw them).
    @ViewBuilder
    private func inbox(width: CGFloat, openID: String = "r-open") -> some View {
        let team = team
        let items = Desk.openItems([team])
        let situation = Situation(teams: [team], items: items)
        let layout = InboxLayout(width: width)
        let open = UIFixtures.item(openID, in: team)
        let controller = InboxController()
        let inboxView = { (part: InboxPile.Part) in
            InboxPile(items: items, situation: situation, now: now, isStatic: true, part: part, selection: .constant(open.id), controller: controller)
        }
        let detail = RequestDetail(
            item: open, draft: DeskDraft(text: "Let us go with CSV.", optionKey: "csv"), status: .idle, now: now, isStatic: true,
            showsAnswer: !layout.hasBoxColumn, onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
        )
        if !layout.isSplit {
            inboxView(.all)
        } else if layout.hasBoxColumn {
            InboxSplit(layout: layout) {
                VStack(alignment: .leading, spacing: 12) { inboxView(.top); inboxView(.list) }.padding(.horizontal, 16)
            } detail: {
                InboxDetailColumns {
                    detail.padding(16)
                } box: {
                    AnswerSlot(
                        item: open, draft: DeskDraft(text: "Let us go with CSV.", optionKey: "csv"), status: .idle, isStatic: true,
                        onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
                    ).padding(16)
                }
            }
        } else {
            InboxSplit(layout: layout) {
                VStack(alignment: .leading, spacing: 12) { inboxView(.top); inboxView(.list) }.padding(.horizontal, 16)
            } detail: {
                detail.padding(16)
            }
        }
    }

    private func expectDrawn(_ width: CGFloat, _ layout: InboxLayout, scheme: ColorScheme = .light, name: String) {
        #expect(InboxLayout(width: width) == layout, "\(name) is \(width) points wide")
        // The picture is the window's width and the render pads it by 16 on each side: the content gets what is left.
        let content = inbox(width: width).frame(width: width - 32, alignment: .topLeading)
        let result = Snapshot.capture(name, content, scheme: scheme, width: width)
        #expect(!result.png.isEmpty, "\(name) was not drawn")
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the window is \(width)")
        #expect(result.size.height > 200)
    }

    @Test("a phone, and an iPad in Split View a third or two thirds wide, are one column")
    func oneColumn() {
        expectDrawn(390, .phone, name: "inbox-phone")
        expectDrawn(639, .phone, name: "inbox-split-two-thirds")
    }

    @Test("an iPad mini and an 11-inch iPad in portrait, and an 11-inch in landscape, have the list beside the open request")
    func wide() {
        expectDrawn(744, .wide, name: "inbox-ipad-mini-portrait")
        expectDrawn(834, .wide, scheme: .light, name: "inbox-ipad-portrait")
        expectDrawn(834, .wide, scheme: .dark, name: "inbox-ipad-portrait")
        expectDrawn(1194, .wide, name: "inbox-ipad-landscape")
        expectDrawn(1024, .wide, name: "inbox-ipad-12-portrait")
    }

    /// The request of the shared sample that has an explanation (`testdata/request-explanation.sample.json`), as the node serves it.
    private func explained(from file: String = #filePath) throws -> [String: Any] {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        var json = try JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("testdata/request-explanation.sample.json"))) as! [String: Any]
        json["id"] = "r-explained"
        return json
    }

    @Test("an explanation is drawn in the body of the request: the summary, the background, and the parts in one column on a phone and two to a row when wide")
    func explanation() throws {
        let team = UIFixtures.team(extra: [try explained()], replacing: true)
        let item = UIFixtures.item("r-explained", in: team)
        #expect(item.request.explanation != nil, "the sample is read")
        for (width, layout) in [(CGFloat(390), InboxLayout.phone), (CGFloat(834), .wide)] {
            let detail = RequestDetail(
                item: item, draft: DeskDraft(), status: .idle, now: now, isStatic: true, layout: layout, showsAnswer: true,
                onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
            )
            for scheme in [ColorScheme.light, .dark] where width == 390 || scheme == .light {
                let result = Snapshot.capture("explanation", detail.frame(width: width - 32, alignment: .topLeading), scheme: scheme, width: width)
                #expect(!result.png.isEmpty && result.size.width == width, "the explanation at \(width) (\(scheme)): \(result.size.width) wide")
            }
        }
    }

    @Test("a window 1,400 points wide has three columns, and the box to decide is the right one")
    func veryWide() {
        expectDrawn(1440, .veryWide, name: "inbox-very-wide")
        expectDrawn(1440, .veryWide, scheme: .dark, name: "inbox-very-wide")
    }
}
#endif
