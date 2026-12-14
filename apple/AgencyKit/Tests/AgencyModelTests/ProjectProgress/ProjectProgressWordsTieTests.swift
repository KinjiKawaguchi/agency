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
            ("pickedDone", ["1〜3 時間前", "7", "2"], W.pickedDone("1〜3 時間前", "7", "2")), ("pickedStalled", ["2", "3"], W.pickedStalled("2", "3")),
            ("clear", [], W.clear), ("open", ["Forms"], W.open("Forms")), ("rampFrom", ["24"], W.rampFrom("24")), ("rampTo", [], W.rampTo), ("lastMove", ["5分"], W.lastMove("5分")),
            ("noMove", ["24"], W.noMove("24")), ("stalled", ["3"], W.stalled("3")), ("waiting", ["2"], W.waiting("2")),
            ("tasksCaption", ["9", "14"], W.tasksCaption("9", "14")), ("tasksOf", ["Forms", "9", "14", "3"], W.tasksOf("Forms", "9", "14", "3")), ("doneOf", ["Forms", "9", "14"], W.doneOf("Forms", "9", "14")),
            ("doneSegment", ["1 時間以内", "2"], W.doneSegment("1 時間以内", "2")), ("doneBefore", ["4"], W.doneBefore("4")),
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
