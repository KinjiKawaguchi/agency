@testable import AgencyModel
import Foundation
import Testing

@Suite("Durations")
struct DurationFormatTests {
    @Test("minutes under an hour, hours under two days, days above")
    func text() {
        #expect(DurationFormat.text(0) == "0分")
        #expect(DurationFormat.text(45 * 60) == "45分")
        #expect(DurationFormat.text(5400) == "1.5時間")
        #expect(DurationFormat.text(12 * 3600) == "12時間")
        #expect(DurationFormat.text(36 * 3600) == "36時間")
        #expect(DurationFormat.text(3 * 86_400) == "3日")
        #expect(DurationFormat.text(5 * 86_400 + 43_200) == "5.5日")
    }

    @Test("an axis tops out at a round number of one unit and writes every tick in it")
    func axis() {
        let hours = DurationFormat.axis(upTo: 5.5 * 3600)
        #expect(hours.max == 10 * 3600)
        #expect([hours.max, hours.max / 2, 0].map(hours.text) == ["10時間", "5時間", "0時間"])
        let days = DurationFormat.axis(upTo: 3 * 86_400)
        #expect(days.max == 5 * 86_400)
        #expect(days.text(days.max / 2) == "2.5日")
        let minutes = DurationFormat.axis(upTo: 20 * 60)
        #expect(minutes.max == 20 * 60)
        #expect(minutes.text(0) == "0分")
    }

    @Test("an axis up to exactly two days is still in hours, and one past it is in days")
    func twoDays() {
        #expect(DurationFormat.axis(upTo: 2 * 86_400).max == 50 * 3600)
        #expect(DurationFormat.axis(upTo: 2 * 86_400 + 1).max == 5 * 86_400)
        #expect(DurationFormat.axis(upTo: 3599).text(1800) == "30分")
        #expect(DurationFormat.axis(upTo: 3600).text(0) == "0時間")
    }

    @Test("there is still an axis when there is nothing to draw")
    func empty() {
        #expect(DurationFormat.axis(upTo: 0).max > 0)
    }

    @Test("axis tops round up to 1, 2 or 5 times a power of ten")
    func tops() {
        #expect([0, 0.8, 1.2, 3, 7, 120, 5000].map(DurationFormat.niceMax) == [1, 1, 2, 5, 10, 200, 5000])
    }
}
