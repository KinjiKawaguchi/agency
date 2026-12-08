@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

@Suite("Funding summary and wording")
struct FundingSummaryTests {
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    private func funding(_ windows: String, readAt: String? = "2026-11-24T11:00:00Z") -> Funding {
        let read = readAt.map { #","readAt":"\#($0)""# } ?? ""
        let json = #"{"id":"sub","label":"Team plan","kind":"subscription","windows":[\#(windows)]\#(read)}"#
        return try! JSONDecoder().decode(Funding.self, from: Data(json.utf8))
    }

    @Test("lists the weekly window first and projects each one with the forecast the node gave it")
    func weeklyFirst() {
        let five = #"{"name":"fiveHour","lengthHours":5,"utilization":40,"resetsAt":"2026-11-24T14:00:00Z","forecast":{"projectedAtReset":95,"hasPace":true,"status":"onPace"}}"#
        let seven = #"{"name":"sevenDay","lengthHours":168,"utilization":10,"resetsAt":"2026-11-27T12:00:00Z","forecast":{"projectedAtReset":30,"hasPace":true,"status":"unused"}}"#
        let summary = FundingSummary(funding: funding("\(five),\(seven)"), now: now)
        #expect(summary.windows.map(\.name) == [.sevenDay, .fiveHour])
        var statuses: [WindowStatus] = []
        for window in summary.windows {
            guard case .projected(_, let forecast) = window else { Issue.record("expected a projection for \(window.name)"); return }
            statuses.append(forecast.status)
        }
        #expect(statuses == [.waste, .ok], "the statuses are the node's")
    }

    @Test("a window read before its reset that the node gave no forecast of says its use and that there is no forecast, with no figure of the app's own")
    func unforecast() {
        let five = #"{"name":"fiveHour","lengthHours":5,"utilization":40,"resetsAt":"2026-11-24T14:00:00Z"}"#
        let unknown = #"{"name":"sevenDay","lengthHours":168,"utilization":10,"resetsAt":"2026-11-27T12:00:00Z","forecast":{"projectedAtReset":30,"status":"somethingNew"}}"#
        let summary = FundingSummary(funding: funding("\(five),\(unknown)"), now: now)
        #expect(summary.windows == [.unforecast(.sevenDay, used: 10, resetsAt: Timestamp.date(from: "2026-11-27T12:00:00Z")!), .unforecast(.fiveHour, used: 40, resetsAt: Timestamp.date(from: "2026-11-24T14:00:00Z")!)])
    }

    @Test("a window the node has no reading of is not started, and one read before its reset has no forecast")
    func notStartedAndStale() {
        let old = #"{"name":"fiveHour","lengthHours":5,"utilization":40,"resetsAt":"2026-11-24T10:00:00Z"}"#
        let summary = FundingSummary(funding: funding(old), now: now)
        #expect(summary.windows == [.notStarted(.sevenDay), .stale(.fiveHour)])
    }

    @Test("the node's recorded answer: a subscription with both windows read, and a key whose usage is unknown")
    func recorded() throws {
        let me = Fixture.decode(Me.self, "me-funding")
        let summaries = me.funding.map { FundingSummary(funding: $0, now: now) }
        #expect(summaries.map(\.label) == ["Max", "API"])
        #expect(summaries.map(\.kind) == [.subscription, .apiKey])
        #expect(summaries[0].readAt?.text == "2026-11-24T11:57:00Z")
        #expect(summaries[0].windows.map(\.name) == [.sevenDay, .fiveHour])
        for window in summaries[0].windows {
            guard case .projected(_, let forecast) = window else { Issue.record("expected a projection for \(window.name)"); return }
            #expect(forecast.status == .overrun)
        }
        #expect(summaries[1].windows.isEmpty)
        #expect(summaries[1].readAt == nil)
    }

    @Test("a source with no windows says its usage is unknown, not that the windows have not started")
    func unknown() {
        let summary = FundingSummary(funding: funding("", readAt: nil), now: now)
        #expect(summary.windows.isEmpty)
        #expect(summary.readAt == nil)
    }

    @Test("money, percent and dates read as the web client writes them")
    func format() throws {
        #expect(JaFormat.money(0.5) == "$0.50")
        #expect(JaFormat.money(9.994) == "$9.99")
        #expect(JaFormat.money(12.4) == "$12")
        #expect(JaFormat.money(1234.5) == "$1,235")
        #expect(JaFormat.money(1_234_567) == "$1,234,567")
        #expect(JaFormat.percent(61.5) == "62%")
        let utc = try #require(TimeZone(identifier: "UTC"))
        #expect(JaFormat.dateTime(now, in: utc) == "11月24日 12:00")
    }

    @Test("the Japanese funding text joins its sentences with no space, says あと or 後 but not both, and keeps its parentheses full-width")
    func japaneseText() throws {
        let statuses: [WindowStatus] = [.waste, .ok, .overrun]
        var texts: [String] = []
        let offsets: [TimeInterval] = [90 * 60, 3 * 3600, 6 * 86_400, 5 * 86_400 + 3 * 3600]
        for offset in offsets {
            let resetsAt = now.addingTimeInterval(offset)
            texts.append(Ja.Funding.noForecastText(resetsAt: resetsAt, now: now))
            for status in statuses {
                let reset = Ja.Funding.resetLine(JaFormat.dateTime(resetsAt), relative: Ago.text(from: resetsAt, now: now), projected: JaFormat.percent(105))
                texts.append(Ja.Funding.forecastText(reset: reset, hit: Ja.Funding.hitLine(JaFormat.dateTime(resetsAt)), verdict: Ja.Funding.verdict(status)))
                texts.append(Ja.Funding.forecastText(reset: reset, hit: nil, verdict: Ja.Funding.verdict(status)))
            }
        }
        let doubledTime = try NSRegularExpression(pattern: "あと[^）。]*後")
        for text in texts {
            #expect(!text.contains("。 ") && !text.contains("。　"), "a space after a full stop in \(text)")
            #expect(doubledTime.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)) == nil, "あと and 後 in \(text)")
            #expect(!text.contains("(") && !text.contains(")"), "half-width parentheses in \(text)")
        }
        #expect(Ja.Funding.noForecastText(resetsAt: now.addingTimeInterval(6 * 86_400), now: now).contains("（あと 6 日）。ノードは"))
    }
}
