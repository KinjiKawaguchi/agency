#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The line the desk says when it was asked to show only one team, drawn at phone width: a line and one link, nothing when every team is shown.
@MainActor
@Suite("Desk scope renderings", .serialized)
struct DeskScopeSnapshotTests {
    @Test("a team shown alone and a team the account does not have each draw a line and the link that shows every team, and every team draws nothing")
    func lines() {
        let all = Snapshot.render(DeskScopeLine(scope: .all))
        #expect(all.size.height <= 40, "nothing to say is no line: \(all.size.height) points (the frame's own padding)")
        #expect(Snapshot.render(DeskScopeLine(scope: .reading)).size.height <= 40, "a team still being read says nothing yet")
        for (name, scope) in [("team", DeskScope.team(label: UIFixtures.longJapaneseTitle)), ("missing", .missing(id: UIFixtures.longJapaneseTitle))] {
            let drawn = Snapshot.capture("desk-scope-\(name)", DeskScopeLine(scope: scope))
            #expect(!drawn.png.isEmpty && drawn.size.width == Snapshot.phoneWidth, "\(name) fits the screen")
            #expect(drawn.size.height > all.size.height + 20, "\(name) says a line and has a link: \(drawn.size.height) points")
        }
    }

    @Test("the words: that only the team is shown, and that the account has no such team and every team is shown")
    func words() {
        #expect(Ja.Desk.onlyTeam("App") == "App だけを表示しています。")
        #expect(Ja.Desk.noSuchTeam("nobody") == "チーム「nobody」はありません。すべてのチームを表示しています。")
        #expect(Ja.Desk.showAllTeams == "すべてのチームを表示")
        #expect(Ja.Evaluation.noSuchOrg("nowhere", shown: "Acme") == "組織「nowhere」はありません。Acme を表示しています。")
    }
}
#endif
