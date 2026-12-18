@testable import AgencyModel
import Foundation
import Testing

/// The words are the web's, letter for letter, read from `web/src/i18n/ja/convergence.ts`: a change on either side fails here.
@Suite("The versions' words are the web's")
struct ConvergenceWordsTieTests {
    private typealias W = Ja.Convergence

    @Test("each word of the region is the web's, read from the web's file")
    func region() throws {
        let pairs: [(key: String, args: [String], app: String)] = [
            ("title", [], W.title), ("what", [], W.what), ("loading", [], W.loading), ("newest", ["7"], W.newest("7")),
            ("newestSince", ["7", "10 分前"], W.newestSince("7", "10 分前")), ("thisNode", [], W.thisNode), ("upToDate", ["7"], W.upToDate("7")),
            ("behind", ["6", "7"], W.behind("6", "7")), ("tookAt", ["10 分前"], W.tookAt("10 分前")), ("late", [], W.late), ("notOffered", ["0.4.1"], W.notOffered("0.4.1")),
            ("reasons.couldNotReach", [], W.reason(.couldNotReach)), ("reasons.refused", [], W.reason(.refused)), ("reasons.notServed", [], W.reason(.notServed)),
            ("reasons.badAnswer", [], W.reason(.badAnswer)), ("reasons.notAsked", [], W.reason(.notAsked)), ("reasons.unknown", [], W.reason(.unknown)),
            ("team.applied", ["7"], W.Team.applied("7")), ("team.notSaid", [], W.Team.notSaid), ("team.notStarted", [], W.Team.notStarted), ("team.notConfigured", [], W.Team.notConfigured),
        ]
        let differences = try WebWords.named("convergence").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
