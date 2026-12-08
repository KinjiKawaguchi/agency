@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

/// The forecast is the node's: these tests give the node's words and look for them on the card, and hold no cut of the app's own.
@Suite("Usage window forecast")
struct WindowForecastTests {
    private static let hour: TimeInterval = 3600
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    private func iso(_ date: Date) -> String { Timestamp.string(from: date) }

    /// A window that is `elapsed` seconds into its length, with the use so far and the forecast the node gave it (`forecast` is the member's JSON, none to leave it out).
    private func reading(hours: Int, elapsed: TimeInterval, utilization: Int, forecast: String? = nil) -> UsageWindow {
        let resets = now.addingTimeInterval(TimeInterval(hours) * Self.hour - elapsed)
        let member = forecast.map { #","forecast":\#($0)"# } ?? ""
        let json = #"{"name":"fiveHour","lengthHours":\#(hours),"utilization":\#(utilization),"resetsAt":"\#(iso(resets))"\#(member)}"#
        return try! JSONDecoder().decode(UsageWindow.self, from: Data(json.utf8))
    }

    private func five(_ forecast: String?, elapsed: TimeInterval = 2.5 * 3600, used utilization: Int = 45) -> WindowForecast? {
        WindowForecast(reading: reading(hours: 5, elapsed: elapsed, utilization: utilization, forecast: forecast), now: now)
    }

    @Test("the status, the projection and when the window is full are the node's, whatever the use so far would make of them")
    func nodesWords() throws {
        // 45% used half way through would make 90% and "on pace"; the node says it will run out, and the card says what the node says.
        let forecast = try #require(five(#"{"projectedAtReset":123,"fullAt":"\#(iso(now.addingTimeInterval(3600)))","hasPace":true,"status":"willRunOut"}"#))
        #expect(forecast.status == .overrun && forecast.projectedAtReset == 123 && forecast.hitAt == now.addingTimeInterval(3600) && forecast.hasPace == true)
        #expect(five(#"{"projectedAtReset":30,"hasPace":true,"status":"unused"}"#)?.status == .waste)
        #expect(five(#"{"projectedAtReset":90,"hasPace":true,"status":"onPace"}"#)?.status == .ok)
        #expect(five(#"{"projectedAtReset":90,"hasPace":true,"status":"onPace"}"#)?.hitAt == nil)
    }

    @Test("a forecast the node left out, one with a status this app does not know, and one that cannot be read are no forecast, and the window is still read")
    func noForecast() {
        #expect(five(nil) == nil)
        #expect(five(#"{"projectedAtReset":90,"hasPace":true,"status":"somethingNew"}"#) == nil)
        let broken = reading(hours: 5, elapsed: 3600, utilization: 40, forecast: #"{"projectedAtReset":"a lot","status":"onPace"}"#)
        #expect(broken.forecast == nil && broken.utilization == 40, "a forecast that cannot be read does not fail the window")
    }

    @Test("a node that does not say whether there is a pace leaves it unsaid, and the app says neither")
    func paceUnsaid() throws {
        #expect(try #require(five(#"{"projectedAtReset":90,"status":"onPace"}"#)).hasPace == nil)
        #expect(try #require(five(#"{"projectedAtReset":45,"hasPace":false,"status":"onPace"}"#)).hasPace == false)
    }

    @Test("gives no forecast once the reset has passed, since the reading is out of date")
    func passed() {
        let past = try! JSONDecoder().decode(
            UsageWindow.self,
            from: Data(#"{"name":"fiveHour","lengthHours":5,"utilization":50,"resetsAt":"\#(iso(now.addingTimeInterval(-1)))","forecast":{"projectedAtReset":99,"status":"onPace"}}"#.utf8))
        #expect(WindowForecast(reading: past, now: now) == nil)
    }

    @Test("the time the node's pace reaches a percent: only with a pace the node says, before the reset, and not for one already reached")
    func reach() throws {
        // Half of a 7-day window gone at 40%: the node says 80% at the reset, so 60% comes 42 hours from now.
        let week = reading(hours: 168, elapsed: 84 * Self.hour, utilization: 40, forecast: #"{"projectedAtReset":80,"hasPace":true,"status":"onPace"}"#)
        let half = try #require(WindowForecast(reading: week, now: now))
        #expect(half.reaches(percent: 60) == now.addingTimeInterval(42 * Self.hour))
        #expect(half.reaches(percent: 40) == nil && half.reaches(percent: 90) == nil)
        let noPace = reading(hours: 168, elapsed: 84 * Self.hour, utilization: 40, forecast: #"{"projectedAtReset":40,"hasPace":false,"status":"onPace"}"#)
        #expect(WindowForecast(reading: noPace, now: now)?.reaches(percent: 40.5) == nil)
        let unsaid = reading(hours: 168, elapsed: 84 * Self.hour, utilization: 40, forecast: #"{"projectedAtReset":80,"status":"onPace"}"#)
        #expect(WindowForecast(reading: unsaid, now: now)?.reaches(percent: 60) == nil, "a pace the node did not say is not taken")
    }

    @Test("the app holds no cut of its own: the source of the model names neither the share of the window nor the percent a verdict turns on")
    func noCut() throws {
        let source = try String(contentsOfFile: #filePath.replacingOccurrences(of: "Tests/AgencyModelTests/Funding/WindowForecastTests.swift", with: "Sources/AgencyModel/Funding/WindowForecast.swift"), encoding: .utf8)
        #expect(!source.contains("wasteBelowPercent") && !source.contains("minimumElapsedShare") && !source.contains("0.02") && !source.contains("85"))
    }
}
