@testable import AgencyModel
import Foundation
import Testing

/// The bars' words are the web's, letter for letter, read from `web/src/i18n/ja/projectProgress.ts` and `durationUnits.ts`: a change on either side fails here. The web's `open` (the way into a
/// project's page) is not built: the app has no page of a project.
@Suite("The projects' progress words are the web's")
struct ProjectProgressWordsTieTests {
    private typealias W = Ja.ProjectProgress

    @Test("each word of the bars is the web's, read from the web's file")
    func bars() throws {
        let pairs: [(key: String, args: [String], app: String)] = [
            ("what", [], W.what), ("label", [], W.label), ("projects", ["12"], W.projects("12")),
            ("windows.lastHour", [], W.Windows.lastHour), ("windows.between", ["1", "3"], W.Windows.between("1", "3")),
            ("picked", ["1〜3 時間前", "7", "2"], W.picked("1〜3 時間前", "7", "2")), ("pickedStalled", ["2", "3"], W.pickedStalled("2", "3")),
            ("clear", [], W.clear), ("open", ["Forms"], W.open("Forms")), ("rampFrom", ["24"], W.rampFrom("24")), ("rampTo", [], W.rampTo), ("lastMove", ["5分"], W.lastMove("5分")),
            ("noMove", ["24"], W.noMove("24")), ("stalled", ["3"], W.stalled("3")), ("waiting", ["2"], W.waiting("2")),
            ("tasksDone", ["9", "14", "3"], W.tasksDone("9", "14", "3")), ("tasksOf", ["Forms", "9", "14", "3"], W.tasksOf("Forms", "9", "14", "3")),
            ("bar", ["Forms", "4"], W.bar("Forms", "4")), ("segment", ["1 時間以内", "2"], W.segment("1 時間以内", "2")),
            ("failed", [], W.failed), ("reload", [], W.reload), ("teamUnread", [], W.teamUnread), ("cut", [], W.cut),
        ]
        let differences = try WebWords.named("projectProgress").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the units of a span are the web's")
    func units() throws {
        let web = try WebWords.named("durationUnits")
        #expect(web.text("minute") == W.minutes("") && web.text("hour") == W.hours("") && web.text("day") == W.days(""))
    }
}
