@testable import AgencyModel
import Foundation
import Testing

/// The words under a subscription's bar are the web's, letter for letter, read from `web/src/i18n/ja/funding.ts`.
@Suite("The subscription card's words are the web's")
struct FundingWordsTieTests {
    private static func built() -> [(key: String, args: [String], app: String)] {
        [
            ("reachesThreshold", ["P", "T"], Ja.Funding.reachesThreshold("P", "T")),
            ("reachesThresholdTitle", [], Ja.Funding.reachesThresholdTitle),
            ("limitTitle", [], Ja.Funding.limitTitle),
            ("expected", ["P"], Ja.Funding.expected("P")),
            ("expectedTitle", [], Ja.Funding.expectedTitle),
            ("noPace", [], Ja.Funding.noPace),
            ("noPaceTitle", [], Ja.Funding.noPaceTitle),
            ("over", ["P"], Ja.Funding.over("P")),
            ("resets", ["W"], Ja.Funding.resets("W")),
            ("resetsIn", ["W", "L"], Ja.Funding.resetsIn("W", "L")),
            ("same", ["S", "N"], Ja.Funding.same("S", "N")),
            ("sameTitle", [], Ja.Funding.sameTitle),
        ]
    }

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let differences = try WebWords.named("funding").mismatches(Self.built())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("every word the web has is built")
    func accountedFor() throws {
        let unnamed = try WebWords.named("funding").entries.keys.filter { key in !Self.built().contains { $0.key == key } }.sorted()
        #expect(unnamed.isEmpty, Comment(rawValue: "not built: \(unnamed.joined(separator: ", "))"))
    }
}
