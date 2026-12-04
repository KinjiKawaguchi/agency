import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The text of a KPI's number is the web's, for the same number: `testdata/kpi-value-texts.json` is the table both clients read, made by running the web's `formatKpiValue` on each case
/// (agency#2044). This app writes Japanese only, so the Japanese cases are compared here; a case that differs is a number that reads differently on the two clients.
@Suite("A KPI's number reads as it does on the web")
struct KpiValueTextsTests {
    private struct Table: Decodable {
        struct Case: Decodable {
            let name: String
            let unit: String
            let currency: String?
            let value: Double
            let locale: String
            let text: String
        }

        let cases: [Case]
    }

    private static func table(from file: String = #filePath) throws -> Table {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        return try JSONDecoder().decode(Table.self, from: Data(contentsOf: url.appendingPathComponent("testdata/kpi-value-texts.json")))
    }

    private static func unit(of kase: Table.Case) -> Kpi.Unit {
        switch kase.unit {
        case "money": .money(currency: kase.currency ?? "")
        case "percent": .percent
        case "count": .count
        case "ratio": .ratio
        case "seconds": .seconds
        default: .unknown(kase.unit)
        }
    }

    @Test("every Japanese case of the table is written as the web writes it")
    func sameAsTheWeb() throws {
        let cases = try Self.table().cases.filter { $0.locale == "ja" }
        #expect(cases.count >= 40, "the table has its cases")
        let differing = cases.compactMap { kase -> String? in
            let text = OutcomeFormat.value(kase.value, unit: Self.unit(of: kase))
            return text == kase.text ? nil : "\(kase.name): the app writes \(text), the web writes \(kase.text)"
        }
        #expect(differing.isEmpty, Comment(rawValue: differing.joined(separator: "\n")))
    }

    @Test("the table covers each unit the node sends, and a case for each locale the web has")
    func coversTheUnits() throws {
        let cases = try Self.table().cases
        #expect(Set(cases.map(\.unit)).isSuperset(of: ["money", "percent", "count", "ratio", "seconds"]))
        #expect(Set(cases.map(\.locale)) == ["en", "ja"])
    }
}
