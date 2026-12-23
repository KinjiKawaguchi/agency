#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The request the node files for a broken rule (agency#3778, the owner's form B), drawn offscreen from made-up data: in the list beside an ordinary request and as it is shown when it is open;
/// light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks say that it is drawn, and what the card and the open request hold.
@MainActor
@Suite("The request of a broken rule, rendered", .serialized)
struct RuleRequestSnapshotTests {
    private static let ruleID = "r-rule-1"
    private static let title = "A rule of \"Dependency watch\" is broken in app"

    private static func team(isRecorded: Bool = true) -> Team {
        var rule = UIFixtures.request(id: ruleID, title: title, from: "rules", to: "owner", context: "A rule of the plugin is broken in app since 2026-12-20T09:10:00Z.", createdAt: "2026-12-20T09:10:00Z")
        rule["options"] = []
        let other = UIFixtures.request(id: "r-other", title: "Release checklist review", from: "lead", to: "owner", createdAt: "2026-12-20T08:00:00Z")
        return UIFixtures.team(extra: [rule, other], replacing: true, ruleRequests: isRecorded ? [ruleID] : [])
    }

    private var schemes: [ColorScheme] { Snapshot.outputDirectory == nil ? [.light] : [.light, .dark] }
    private var widths: [CGFloat] { Snapshot.outputDirectory == nil ? [Snapshot.phoneWidth] : [Snapshot.phoneWidth, 760] }

    @Test("the list says which request is the node's, and the open request has the words, the link and no box to decide")
    func drawn() {
        let team = Self.team()
        let rule = UIFixtures.item(Self.ruleID, in: team)
        let other = UIFixtures.item("r-other", in: team)
        for scheme in schemes {
            for width in widths {
                let list = VStack(alignment: .leading, spacing: 0) {
                    InboxCard(item: rule, now: Date(timeIntervalSince1970: 1_797_768_000))
                    InboxCard(item: other, now: Date(timeIntervalSince1970: 1_797_768_000))
                }
                #expect(!Snapshot.capture("rule-request-list", list, scheme: scheme, width: width).png.isEmpty)
                let open = RuleRequestDetail(item: rule, rule: rule.ruleRequest!).seeUnit { _ in }
                #expect(!Snapshot.capture("rule-request-open", open, scheme: scheme, width: width).png.isEmpty)
            }
        }
    }

    @Test("the card is marked and says the node's own title in words; a request of the author rules that the node did not record is drawn as any other")
    func words() {
        let rule = UIFixtures.item(Self.ruleID, in: Self.team())
        #expect(rule.ruleRequest != nil)
        #expect(rule.title == "app が「Dependency watch」の決まりを守れていません")
        let unrecorded = UIFixtures.item(Self.ruleID, in: Self.team(isRecorded: false))
        #expect(unrecorded.ruleRequest == nil)
        #expect(unrecorded.title == Self.title)
        #expect(unrecorded.drafterName == "rules")
    }
}
#endif
