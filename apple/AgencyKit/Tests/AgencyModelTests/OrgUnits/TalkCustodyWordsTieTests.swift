@testable import AgencyModel
import Foundation
import Testing

/// The words are the web's, letter for letter, read from `web/src/i18n/ja/teamTalk.ts`: a change on either side fails here.
@Suite("The talk custody words are the web's")
struct TalkCustodyWordsTieTests {
    private typealias W = Ja.TalkCustody

    @Test("each word of the section is the web's, read from the web's file")
    func section() throws {
        let pairs: [(key: String, args: [String], app: String)] = [
            ("title", [], W.title), ("orgSaysNothing", [], W.orgSaysNothing), ("hardwareOnly", [], W.hardwareOnly), ("browsersToo", [], W.browsersToo),
            ("letBrowsers", [], W.letBrowsers), ("onlyHardware", [], W.onlyHardware), ("browserCaution", [], W.browserCaution),
            ("waitingBrowsers", [], W.waitingBrowsers), ("waitingHardware", [], W.waitingHardware), ("notChanged", [], W.notChanged), ("busy", [], W.busy),
        ]
        let differences = try WebWords.named("teamTalk").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
