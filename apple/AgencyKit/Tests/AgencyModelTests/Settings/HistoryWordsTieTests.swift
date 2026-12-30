@testable import AgencyModel
import Foundation
import Testing

/// The words the app and the web both say of the history are the web's, letter for letter, read from `web/src/i18n/ja/history.ts`. The app lists versions and the web lists changes, so the words of a version
/// (its number, its signature, its gaps) are the app's own.
@Suite("The words of the history of an org's versions are the web's")
struct HistoryWordsTieTests {
    @Test("each word is the web's, read from the web's files")
    func same() throws {
        typealias H = Ja.Settings.History
        let pairs: [(key: String, args: [String], app: String)] = [
            ("signedBy", ["K"], H.signedBy("K")),
            ("noChanges", [], H.noChanges),
        ]
        let differences = try WebWords.named("history").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
