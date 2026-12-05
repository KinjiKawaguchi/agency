@testable import AgencyAPI
import Foundation
import Testing

/// A count from a node is at most `WireNumber.maxCount`, so that the sums the app makes of counts (the kinds of merged pull requests and the reverts of a day, the buckets of a series)
/// cannot pass `Int.max` and stop the app. The property test of `WireFuzzTests` reaches the sums made while decoding; these pin the bound, which the sums made after it rest on.
struct WireCountBoundTests {
    private let largest = WireNumber.maxCount

    private func counts(_ value: String) -> Data {
        Data(#"{"feat":\#(value),"fix":\#(value),"refactor":\#(value),"docs":\#(value),"test":\#(value),"chore":\#(value),"other":\#(value)}"#.utf8)
    }

    @Test("every count at the largest a node may send adds up without ending the app")
    func largestSums() throws {
        let merged = try JSONDecoder().decode(MergedCounts.self, from: counts(String(largest)))
        #expect(merged.feat == largest)
        let total = merged.total
        #expect(total == 7 * largest)
        #expect(total + largest > largest)
    }

    @Test("a count past the largest is refused, one at it is not")
    func pastTheLargest() throws {
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(MergedCounts.self, from: counts(String(largest + 1))) }
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(MergedCounts.self, from: counts("9223372036854775807")) }
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(MergedCounts.self, from: counts("1e19")) }
        _ = try JSONDecoder().decode(MergedCounts.self, from: counts(String(largest)))
    }

    @Test("a day's reverts past the largest are refused")
    func revertsPastTheLargest() throws {
        let day = { (reverts: String) in Data(#"{"date":"2026-12-04","reverts":\#(reverts)}"#.utf8) }
        #expect(try JSONDecoder().decode(DayEvaluation.self, from: day(String(largest))).reverts == largest)
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(DayEvaluation.self, from: day(String(largest + 1))) }
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(DayEvaluation.self, from: day("1e19")) }
    }

    @Test("a plan whose budget or share is past the largest is no plan, and so is a sum that is not 100")
    func planPastTheLargest() throws {
        let plan = { (budget: String, share: String) in
            Data(#"{"teams":[{"id":"app","plan":{"allocation":{"newFeature":\#(share),"improvement":0,"maintenance":0,"debt":0,"incident":0},"weeklyBudgetUsd":\#(budget)}}]}"#.utf8)
        }
        #expect(try JSONDecoder().decode(OrgPlans.self, from: plan("140", "100")).byTeam["app"]?.weeklyBudgetUsd == 140)
        #expect(try JSONDecoder().decode(OrgPlans.self, from: plan(String(largest + 1), "100")).byTeam.isEmpty)
        #expect(try JSONDecoder().decode(OrgPlans.self, from: plan("1e19", "100")).byTeam.isEmpty)
        #expect(try JSONDecoder().decode(OrgPlans.self, from: plan("140", "1e19")).byTeam.isEmpty)
    }

    @Test("a series with counts past the largest is refused")
    func seriesPastTheLargest() throws {
        let buckets = { (first: String) in "[\(first)," + [String](repeating: "0", count: LatencySeries.bucketCount - 1).joined(separator: ",") + "]" }
        let series = { (count: String, first: String) in
            Data(#"{"kind":"serve","name":"GET /api/me","status":"2xx","group":"me","isInNodeRead":false,"count":\#(count),"errors":0,"sumMs":0,"buckets":\#(buckets(first))}"#.utf8)
        }
        _ = try JSONDecoder().decode(LatencySeries.self, from: series(String(largest), String(largest)))
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(LatencySeries.self, from: series(String(largest + 1), String(largest + 1))) }
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(LatencySeries.self, from: series("9223372036854775807", "9223372036854775807")) }
    }
}
