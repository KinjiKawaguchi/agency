@testable import AgencyModel
import Foundation
import Testing

/// The words of a version's signature and of whose key signed it are the web's, letter for letter, read from `web/src/i18n/ja/history.ts`.
@Suite("The words of the history of an org's versions are the web's")
struct HistoryWordsTieTests {
    @Test("each word is the web's, read from the web's files")
    func same() throws {
        typealias H = Ja.Settings.History
        let pairs: [(key: String, args: [String], app: String)] = [
            ("signedBy", ["K"], H.signedBy("K")),
            ("signatures.invalid", [], H.signature(.invalid) ?? ""), ("signatures.notChecked", [], H.signature(.notChecked) ?? ""),
            ("notKept", [], H.notKept), ("fork", [], H.fork), ("comparedWith", ["3"], H.comparedWith(3)), ("noChanges", [], H.noChanges),
        ]
        let differences = try WebWords.named("history").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
