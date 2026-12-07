@testable import AgencyModel
import Foundation
import Testing

/// The words of entering a number and of reading its history are the web's, letter for letter, read from `web/src/i18n/ja/outcomes.ts` (`enter`, `history`).
@Suite("The words of a KPI's numbers on the goal tab are the web's")
struct GoalNumbersWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias E = Ja.Outcomes.Enter
        typealias H = Ja.Outcomes.History
        return [
            ("enter.open", [], E.open), ("enter.close", [], E.close), ("enter.day", [], E.day), ("enter.value", [], E.value), ("enter.note", [], E.note),
            ("enter.save", [], E.save), ("enter.saving", [], E.saving), ("enter.saved", ["V", "D"], E.saved("V", day: "D")),
            ("enter.hint.money", ["JPY"], E.hint(currency: "JPY")), ("enter.hint.percent", [], E.hintPercent), ("enter.hint.count", [], E.hintCount),
            ("enter.hint.ratio", [], E.hintRatio), ("enter.hint.seconds", [], E.hintSeconds), ("enter.hint.unknown", [], E.hintUnknown),
            ("enter.again", [], E.again), ("enter.problems.date", [], E.problemDate), ("enter.problems.value", [], E.problemValue), ("enter.problems.note", [], E.problemNote),
            ("enter.full", [], E.full), ("enter.forbidden", [], E.forbidden),
            ("history.show", [], H.show), ("history.hide", [], H.hide), ("history.title", [], H.title), ("history.empty", [], H.empty), ("history.manual", [], H.manual),
            ("history.connector", ["N"], H.connector("N")), ("history.enteredOn", ["W"], H.enteredOn("W")), ("history.replaced", [], H.replaced),
        ]
    }

    @Test("each word is the web's, read from the web's files")
    func same() throws {
        let differences = try WebWords.named("outcomes").mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
