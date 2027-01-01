import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The words the app and the web both say of the history are the web's, letter for letter, read from `web/src/i18n/ja/history.ts`. The app says what is wrong with a change in one
/// sentence, where the web has a word and its reason, so those sentences are the app's own.
@Suite("The words of the history of an org's changes are the web's")
struct HistoryWordsTieTests {
    @Test("each word is the web's, read from the web's files")
    func same() throws {
        typealias H = Ja.Settings.History
        let pairs: [(key: String, args: [String], app: String)] = [
            ("signedBy", ["K"], H.signedBy("K")),
            ("noChanges", [], H.noChanges),
            ("number", ["32"], H.version(32)),
            ("empty", [], H.empty),
            ("notKept.why", [], H.notKept),
        ]
        let differences = try WebWords.named("history").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("an entry is a change with a number, as on the web, and never a 版")
    func neverVersion() {
        typealias H = Ja.Settings.History
        let own: [String?] = [H.version(3), H.empty, H.notKept, H.fork, H.comparedWith(1), H.signature(.invalid), H.signature(.notChecked), Ja.Settings.lead(of: .history)]
        #expect(own.compactMap { $0 }.filter { $0.contains("版") }.isEmpty)
    }
}
