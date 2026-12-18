import Foundation
import Testing

/// What stands around text grows with the text (agency#4690): the rooms of a gauge's names and scale, the rule mark, and the 「?」 of an unknown task state are scaled metrics relative to
/// `.caption`, never a fixed number of points around words that grow. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("Sizes around text grow with the text")
struct DynamicTypeSizesGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("GaugeBar.swift", "@ScaledMetric(relativeTo: .caption) private var namesHeight: CGFloat = 16", "the room of a mark's name grows with the text"),
        ("GaugeBar.swift", "@ScaledMetric(relativeTo: .caption) private var scaleHeight: CGFloat = GaugeScale.baseHeight", "the room of the scale under a bar grows with the text"),
        ("GaugeBar.swift", "@ScaledMetric(relativeTo: .caption) private var height: CGFloat = baseHeight", "the room of a scale drawn alone grows with the text"),
        ("GaugeBar.swift", "Text(mark.name) .font(.caption) .monospacedDigit()", "a mark's name does not move when its digits change"),
        ("OrgUnits/UnitTreeRows.swift", "@ScaledMetric(relativeTo: .caption) private var side: CGFloat = 18", "the rule mark is as big as its 「!」"),
        ("OrgUnits/TaskIcons.swift", "@ScaledMetric(relativeTo: .caption) private var questionSize: CGFloat = 8", "the 「?」 grows with the icon it stands in"),
        ("OrgUnits/TaskIcons.swift", ".font(.system(size: questionSize, weight: .bold))", "the 「?」 is drawn at that size"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("no fixed height stands around a gauge's names or scale")
    func noFixedRoom() throws {
        let code = try Self.code("GaugeBar.swift")
        for forbidden in ["static let namesHeight", "static let height", ".frame(height: Self.namesHeight)", "Self.height"] {
            #expect(!code.contains(forbidden), "GaugeBar.swift has \(forbidden)")
        }
        #expect(!(try Self.code("OrgUnits/TaskIcons.swift")).contains(".system(size: 8"), "a fixed 8 point 「?」")
    }
}
