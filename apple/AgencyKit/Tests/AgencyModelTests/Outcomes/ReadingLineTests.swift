import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Reading line")
struct ReadingLineTests {
    private let kpis = try! OutcomeSamples.outcomes().series.map(\.kpi)
    private let readings = try! OutcomeSamples.readings().readings

    private func line(_ index: Int) -> ReadingLine {
        let reading = readings[index]
        return ReadingLine(reading: reading, kpi: kpis.first { $0.id == reading.kpi })
    }

    @Test("a ready reading gives the two numbers and the change, the movement, the line that it is not a cause, and what cannot be told apart")
    func ready() throws {
        let line = line(0)
        #expect(line.epic == "Persistent sessions" && line.teamID == readings[0].team && line.kpi == "Activation")
        #expect(line.headline == "完了の前 40%（2026年10月15日）→ 完了のあと 44%（2026年11月10日）")
        let movement = try #require(line.movement)
        #expect(movement.direction == .rose && movement.tone == .better)
        #expect(movement.text == "上がった +4ポイント（+10%）良\u{2060}い\u{2060}方")
        #expect(line.note == "完了のあとで数値が動きました。この仕事が動かしたとは言えません。")
        #expect(line.overlap(titleOf: { $0 }) == "同じ期間に完了した次の仕事とは区別できません: app#12")
        #expect(line.overlap(titleOf: { _ in "Search" }) == "同じ期間に完了した次の仕事とは区別できません: Search", "the works are named by the titles the caller gives")
    }

    @Test("the movement says the direction, the change, the node's share as a whole percent with its sign, and better or worse; a share written as 0% has no sign, and none given says none")
    func movementText() throws {
        func text(_ before: Double, _ after: Double, ratio: Double?) throws -> String? {
            let ratioField = ratio.map { #","changeRatio":\#($0)"# } ?? ""
            let json = #"""
            {"team":"app","epic":"e","kpi":"activation","shippedOn":"2026-11-10","state":"ready","before":{"kpi":"activation","date":"2026-11-01","value":\#(before),"source":{"kind":"manual"},"enteredAt":"2026-11-02T00:00:00Z","enteredBy":"owner"},"after":{"kpi":"activation","date":"2026-11-20","value":\#(after),"source":{"kind":"manual"},"enteredAt":"2026-11-21T00:00:00Z","enteredBy":"owner"},"change":\#(after - before)\#(ratioField),"overlapping":[]}
            """#
            return ReadingLine(reading: try JSONDecoder().decode(AimReading.self, from: Data(json.utf8)), kpi: kpis.first { $0.id == "activation" }).movementText
        }
        #expect(try text(40, 45, ratio: 0.125) == "上がった +5ポイント (+13%)良\u{2060}い\u{2060}方")
        #expect(try text(45, 40, ratio: -0.111) == "下がった \u{2212}5ポイント (\u{2212}11%)悪\u{2060}い\u{2060}方")
        #expect(try text(40, 45, ratio: 0.0000001) == "上がった +5ポイント (0%)良\u{2060}い\u{2060}方")
        #expect(try text(40, 45, ratio: nil) == "上がった +5ポイント良\u{2060}い\u{2060}方")
        #expect(try text(40, 40, ratio: 0) == "変わらず 0ポイント (0%)", "the web writes the zero change and the share of an unchanged reading too")
        #expect(try text(40, 40, ratio: nil) == "変わらず 0ポイント")
    }

    @Test("the line under the epic names the aim, and the day the work shipped when the answer has one")
    func aim() throws {
        let line = line(0)
        let shipped = try #require(readings[0].shippedOn)
        #expect(line.aim == "狙い: Activation · \(OutcomeFormat.day(shipped)) 完了")
        let undated = try JSONDecoder().decode(AimReading.self, from: Data(#"{"team":"app","epic":"app#1","kpi":"x","state":"notShipped"}"#.utf8))
        #expect(ReadingLine(reading: undated, kpi: nil).aim == "狙い: x", "no day: nothing in its place")
        #expect(ReadingLine(reading: undated, kpi: nil).epicRef == "app#1")
    }

    @Test("with the day the node made the readings, the days of that year are the short date")
    func shortDays() {
        let line = ReadingLine(reading: readings[0], kpi: kpis[1], today: "2026-11-24")
        #expect(line.headline == "完了の前 40%（10月15日）→ 完了のあと 44%（11月10日）")
    }

    @Test("a ready reading without an overlap says none, and an epic the view no longer lists is named by its reference")
    func readyAlone() {
        let reading = readings[0]
        #expect(ReadingLine(reading: readings[1], kpi: kpis[1]).epic == "app#12")
        #expect(readings[0].overlapping == ["app#12"] && reading.state == .ready)
    }

    @Test("every other state says what is missing, gives no number and no movement, and no note")
    func missing() {
        let sentences = (2..<readings.count).map { line($0) }
        for line in sentences {
            #expect(line.movement == nil && line.note == nil && line.overlapping.isEmpty, Comment(rawValue: line.headline))
            #expect(!line.headline.contains(where: \.isNumber) || line.headline.contains("日") || line.headline.contains("/"), Comment(rawValue: line.headline))
        }
        #expect(sentences[0].headline == "まだ完了していないため、比べる対象がありません。")
        #expect(sentences[1].headline == "完了した日が分からないため、比べられません。")
        #expect(sentences[2].headline.hasPrefix("完了の前の 90 日に数値がありません。") && sentences[2].headline.hasSuffix("以前の日付の数値を入れてください。"))
        #expect(sentences[3].headline == "完了のあとの 90 日に数値がなく、比べられません。これから入れても読めません。")
        #expect(sentences[4].headline.hasPrefix("まだ早すぎます。変化が出るまで 14 日かかります。") && sentences[4].headline.hasSuffix("から読めます。"))
        #expect(sentences[5].headline.hasPrefix("完了の前後の数値が足りません: "))
    }

    @Test("the windows in the words are the node's constants, not numbers written into the words")
    func windows() {
        #expect(Ja.Outcomes.noFollowUp(windowDays: 60).contains("60 日") && !Ja.Outcomes.noFollowUp(windowDays: 60).contains("90"))
        #expect(Ja.Outcomes.noBaseline(day: "x", windowDays: 60).contains("60 日"))
        #expect(Ja.Outcomes.tooEarly(readableFrom: "x", settleDays: 7).contains("7 日") && !Ja.Outcomes.tooEarly(readableFrom: "x", settleDays: 7).contains("14"))
        #expect(AimReading.windowDays == 90 && AimReading.settleDays == 14)
    }

    @Test("the days a reading names are read in Japanese")
    func days() throws {
        let tooEarly = try #require(readings.first { $0.state == .tooEarly })
        let expected = OutcomeFormat.day(try #require(tooEarly.readableFrom))
        #expect(ReadingLine(reading: tooEarly, kpi: nil).headline.contains(expected))
        #expect(expected.contains("年"))
    }

    @Test("a state a newer node has, or a ready reading without its numbers, claims nothing")
    func unreadable() throws {
        let unknown = try JSONDecoder().decode(AimReading.self, from: Data(#"{"team":"app","epic":"app#1","kpi":"x","state":"someday"}"#.utf8))
        #expect(ReadingLine(reading: unknown, kpi: nil).headline == Ja.Outcomes.unreadable)
        let bare = try JSONDecoder().decode(AimReading.self, from: Data(#"{"team":"app","epic":"app#1","kpi":"x","state":"ready"}"#.utf8))
        let line = ReadingLine(reading: bare, kpi: nil)
        #expect(line.headline == Ja.Outcomes.unreadable && line.movement == nil && line.note == nil)
    }

    /// Nothing the page says may say that the work moved a number: a reading is a correlation, never a cause.
    @Test("no word of the page says because, caused, or the work moved it")
    func noCause() {
        let said = (0..<readings.count).flatMap { index -> [String] in
            let line = line(index)
            return [line.headline, line.note, line.overlap(titleOf: { $0 })].compactMap { $0 }
        } + [
            Ja.Outcomes.note, Ja.Outcomes.movement("上がった", change: "+1", ratio: "+10%", tone: Ja.Outcomes.better), Ja.Outcomes.noNumber,
            Ja.Outcomes.unreadable, Ja.Outcomes.rose, Ja.Outcomes.fell, Ja.Outcomes.unchanged, Ja.Outcomes.better, Ja.Outcomes.worse,
            Ja.Outcomes.lastEntered("x"), Ja.Outcomes.lastNumber("1", day: "x"), Ja.Outcomes.title,
        ]
        // "ため" is not on the list: "まだ完了していないため、比べるものがありません" says why nothing can be compared, never why a
        // number moved. What the list holds would claim the work as the cause of a movement.
        let causal = ["おかげ", "せい", "原因", "によって", "効果", "貢献", "ため動", "ため、数値が", "because", "caused", "due to", "thanks to", "result of"]
        for text in said {
            for word in causal {
                #expect(!text.contains(word), Comment(rawValue: "\(word) in: \(text)"))
            }
        }
        #expect(Ja.Outcomes.correlation.contains("動かしたとは言えません"), "the line says it is not a cause")
    }
}
