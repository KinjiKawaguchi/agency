@testable import AgencyModel
import Foundation
import Testing

@Suite("Time left and the fact under a subscription's bar")
struct JaRemainingTests {
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    struct Case: Sendable, CustomTestStringConvertible {
        let left: Double
        let words: String
        var testDescription: String { words }
    }

    static let cases: [Case] = [
        Case(left: 194_340, words: "2 日 5 時間"),
        Case(left: 86_400, words: "1 日"),
        Case(left: 19_859, words: "5 時間 30 分"),
        Case(left: 3_600, words: "1 時間"),
        Case(left: 2_579, words: "42 分"),
        Case(left: 30, words: "1 分"),
        Case(left: 0, words: "0 分"),
        Case(left: -50, words: "0 分"),
    ]

    @Test("the time left is its two largest parts, floored: days and hours from a day on, else hours and minutes", arguments: cases)
    func remaining(_ one: Case) {
        #expect(JaFormat.remaining(until: now.addingTimeInterval(one.left), now: now) == one.words)
    }

    @Test("each fact of the pace has its sentence and the hint that says what it means; a full window has none")
    func pace() {
        let at = now
        #expect(Ja.Funding.pace(.over(threshold: 80))?.text == "80% を超えています")
        #expect(Ja.Funding.pace(.reachesThreshold(percent: 80, at: at))?.text.hasSuffix(" に 80% の見込み") == true)
        #expect(Ja.Funding.pace(.reachesThreshold(percent: 80, at: at))?.hint == Ja.Funding.reachesThresholdTitle)
        #expect(Ja.Funding.pace(.reachesLimit(at: at))?.text.hasSuffix(" に 100% の見込み") == true)
        #expect(Ja.Funding.pace(.reachesLimit(at: at))?.hint == Ja.Funding.limitTitle)
        #expect(Ja.Funding.pace(.expected(percent: 80))?.text == "リセットまで約 80%" && Ja.Funding.pace(.expected(percent: 80))?.hint == Ja.Funding.expectedTitle)
        #expect(Ja.Funding.pace(.noPace)?.text == Ja.Funding.noPace && Ja.Funding.pace(.noPace)?.hint == Ja.Funding.noPaceTitle)
        #expect(Ja.Funding.pace(.none) == nil)
    }
}
