import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The numbers and the arrangement of an explanation")
struct ExplanationFiguresTests {
    @Test("a bar's number is its integer over ten to the power of the decimals, written with that many decimals and never as a float")
    func number() {
        #expect(ExplanationFigures.number(value: 612, decimals: 1) == "61.2")
        #expect(ExplanationFigures.number(value: 5, decimals: 2) == "0.05")
        #expect(ExplanationFigures.number(value: 7, decimals: 3) == "0.007")
        #expect(ExplanationFigures.number(value: 1000, decimals: 1) == "100.0")
        #expect(ExplanationFigures.number(value: 42, decimals: 0) == "42" && ExplanationFigures.number(value: 0, decimals: 0) == "0")
        #expect(ExplanationFigures.number(value: 12345, decimals: 3) == "12.345")
        #expect(ExplanationFigures.number(value: 9, decimals: 9) == "0.009", "no more than three decimals, which the protocol allows")
        #expect(ExplanationFigures.number(value: -612, decimals: 1) == "-61.2", "a negative value is written, not a crash")
        #expect(ExplanationFigures.number(value: -5, decimals: 2) == "-0.05" && ExplanationFigures.number(value: -5, decimals: 0) == "-5")
        #expect(ExplanationFigures.number(value: Int.min, decimals: 3) == "-9223372036854775.808" && ExplanationFigures.number(value: Int.min, decimals: 0) == "-9223372036854775808")
        #expect(ExplanationFigures.number(value: Int.max, decimals: 1) == "922337203685477580.7" && ExplanationFigures.number(value: 0, decimals: 3) == "0.000")
        #expect(ExplanationFigures.number(value: -1000, decimals: -2) == "-1000" && ExplanationFigures.number(value: 7, decimals: Int.max) == "0.007", "a decimals out of 0 to 3 is cut to it")
    }

    @Test("the label beside a bar is the number and the unit when there is one")
    func label() {
        #expect(ExplanationFigures.label(value: 612, decimals: 1, unit: "%") == "61.2%")
        #expect(ExplanationFigures.label(value: 7, decimals: 0, unit: nil) == "7")
        #expect(ExplanationFigures.label(value: 7, decimals: 0, unit: "") == "7")
    }

    private func item(_ value: Int) throws -> Explanation.BarItem {
        try JSONDecoder().decode(Explanation.BarItem.self, from: Data(#"{"label":"a","value":\#(value)}"#.utf8))
    }

    @Test("a bar fills in proportion to the value that fills a bar, or to the largest item, and a value above it is a full bar")
    func fill() throws {
        let items = try [item(50), item(200), item(100)]
        #expect(ExplanationFigures.fill(value: 50, max: 100, items: items) == 0.5)
        #expect(ExplanationFigures.fill(value: 200, max: 100, items: items) == 1, "above the maximum is a full bar and no error")
        #expect(ExplanationFigures.fill(value: 100, max: nil, items: items) == 0.5, "no maximum: the largest item fills")
        #expect(ExplanationFigures.fill(value: 200, max: nil, items: items) == 1)
        #expect(ExplanationFigures.fill(value: 0, max: nil, items: [try item(0)]) == 0, "nothing to scale to fills nothing")
        #expect(ExplanationFigures.fill(value: 5, max: nil, items: []) == 0)
        #expect(ExplanationFigures.fill(value: 5, max: 0, items: items) == 0, "a maximum of nothing is not divided by")
        #expect(ExplanationFigures.fill(value: -5, max: 100, items: items) == 0, "a bar never has a negative length")
    }

    private let text = Explanation.Part.text(title: nil, text: "t", tone: nil)
    private let table = Explanation.Part.table(title: nil, columns: ["", "a"], rows: [["r", "1"]], recommended: 1, tones: [])
    private let delta = Explanation.Part.delta(title: nil, rows: [])
    private let bars = Explanation.Part.bars(title: nil, items: [], decimals: 0, max: nil, unit: nil)
    private let checks = Explanation.Part.checklist(title: nil, items: [])
    private let caution = Explanation.Part.caution(text: "c")

    @Test("in one column every part has its row")
    func oneColumn() {
        let parts = [text, delta, bars, caution]
        #expect(ExplanationFigures.rows(parts, columns: 1).map(\.count) == [1, 1, 1, 1])
    }

    @Test("in two columns two small parts that follow each other stand side by side, and a text, a table, a caution and a source take the row")
    func twoColumns() {
        let rows = ExplanationFigures.rows([text, delta, bars, table, checks, caution, delta, checks, bars], columns: 2)
        #expect(rows.map(\.count) == [1, 2, 1, 1, 1, 2, 1], "a checklist between a table and a caution has no neighbour; the next three small ones are a pair and one alone")
        #expect(rows.flatMap { $0 }.count == 9, "no part is lost or doubled")
        #expect([delta, bars, checks].allSatisfy(ExplanationFigures.isSmall) && ![text, table, caution, Explanation.Part.source(text: "s")].contains(where: ExplanationFigures.isSmall))
    }

    @Test("no parts, no rows")
    func none() {
        #expect(ExplanationFigures.rows([], columns: 2).isEmpty && ExplanationFigures.rows([], columns: 1).isEmpty)
    }
}
