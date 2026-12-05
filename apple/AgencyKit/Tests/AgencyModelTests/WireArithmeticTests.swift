import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

/// What the app does with the largest numbers a node can say: the counts at `WireNumber.maxCount` (and past it, for the answers that do not check their counts), and a cost that no
/// Int holds. A trap ends the process, so each of these is a test that the line is passed at all.
@Suite("The largest numbers from a node are shown and added without a trap")
struct WireArithmeticTests {
    private static let most = WireNumber.maxCount
    private static let hugeCosts: [Double] = [1e308, .greatestFiniteMagnitude, 1e19, 9.3e18, Double(Int.max)]

    private func makeEpic(total: Int, done: Int, doing: Int, blocked: [Int]) throws -> EpicForecast {
        let reasons = blocked.map { #"{"reason":"needsDecision","count":\#($0)}"# }.joined(separator: ",")
        let json = #"{"ref":"app#1","title":"Epic","total":\#(total),"done":\#(done),"doing":\#(doing),"remainingPoints":0,"blocked":[\#(reasons)],"basis":""}"#
        return try JSONDecoder().decode(EpicForecast.self, from: Data(json.utf8))
    }

    @Test("the bar of an epic whose counts are all the largest has no negative or trapped part")
    func epicBar() throws {
        let largest = try makeEpic(total: Self.most, done: Self.most, doing: Self.most, blocked: [Self.most, Self.most, Self.most])
        let segments = Work.segments(of: largest)
        #expect(segments.map(\.kind) == [.done, .doing, .blocked])
        #expect(segments.allSatisfy { $0.count > 0 })
        #expect(Work.blockedTotal(largest) == 3 * Self.most)
        let past = try makeEpic(total: Int.max, done: Int.max, doing: Int.max, blocked: [Int.max, Int.max])
        #expect(Work.blockedTotal(past) == Int.max, "a sum that passes Int.max stops there")
        #expect(Work.segments(of: past).allSatisfy { $0.count > 0 })
    }

    @Test("a cost that no Int holds is shown as a number, and so is a share or a time")
    func hugeAmounts() {
        for cost in Self.hugeCosts {
            #expect(!JaFormat.money(cost).isEmpty)
            #expect(!JaFormat.percent(cost).isEmpty)
            #expect(!DurationFormat.text(cost).isEmpty)
            #expect(!DurationFormat.tidy(cost).isEmpty)
            #expect(EffortAnalysis.shownShare(cost) == Int.max || EffortAnalysis.shownShare(cost) == WireNumber.rounded(cost))
        }
        #expect(JaFormat.money(.infinity).hasPrefix("$"))
        #expect(!JaFormat.percent(.nan).isEmpty)
        #expect(!DurationFormat.text(.infinity).isEmpty)
    }

    @Test("a time far from now is said, and does not trap")
    func farTimes() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        #expect(!Ago.text(from: .distantPast, now: now).isEmpty)
        #expect(!Ago.text(from: .distantFuture, now: now).isEmpty)
        #expect(!Ago.text(from: Date(timeIntervalSince1970: .greatestFiniteMagnitude), now: now).isEmpty)
    }

    @Test("a percentile of buckets that hold the largest counts is read, and so are the rows of series added up")
    func latency() {
        let full = Array(repeating: Self.most, count: LatencySeries.bucketCount)
        #expect(Latency.percentile(of: full, percent: 99) != nil)
        #expect(Latency.percentile(of: Array(repeating: Int.max, count: LatencySeries.bucketCount), percent: 99) != nil, "buckets whose sum passes Int.max")
        let series = (0..<64).map { index in LatencySeries(kind: .serve, name: "GET /a\(index)", group: "g", count: Self.most, errors: Self.most, buckets: [Self.most] + Array(repeating: 0, count: LatencySeries.bucketCount - 1)) }
        let row = Latency.row("g", series)
        #expect(row.count == 64 * Self.most)
        #expect(row.p50 != nil)
        let many = Array(repeating: series[0], count: 4_096 + 1)
        #expect(Latency.row("g", many).count > 0)
    }
}
