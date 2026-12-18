import Foundation
import Testing

/// At large text sizes the head of a message is whole and the composer still shows several lines (agency#4692): the name stands over the time when they do not fit on one line, and the
/// field's tallest size and its placeholder's insets are scaled metrics. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("The conversation at large text sizes")
struct TalkLargeTextGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Talk/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("MessageRow.swift", "let whoAndWhen = ViewThatFits(in: .horizontal) { HStack(alignment: .firstTextBaseline, spacing: 8) { Text(who).font(.subheadline.weight(.semibold)).lineLimit(1)", "the name and the time stand on one line while they fit"),
        ("MessageRow.swift", "VStack(alignment: .leading, spacing: 2) { Text(who).font(.subheadline.weight(.semibold)).wrapping() Text(JaFormat.dateTime(time)).font(.caption).foregroundStyle(.secondary).wrapping() }", "when they do not fit the time goes under the name, and the name wraps whole"),
        ("Composer.swift", "@ScaledMetric(relativeTo: .body) private var tallestField: CGFloat = 120", "the field's tallest size grows with the text"),
        ("Composer.swift", ".frame(minHeight: 44, maxHeight: tallestField)", "the field is drawn at that size"),
        ("Composer.swift", ".padding(.horizontal, placeholderInsetAcross).padding(.vertical, placeholderInsetDown)", "the placeholder keeps its place in the field at every size"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("no fixed tallest size and no fixed placeholder inset is left in the composer")
    func noFixedSizes() throws {
        let code = try Self.code("Composer.swift")
        for forbidden in ["maxHeight: 120", ".padding(.horizontal, 9)", ".padding(.vertical, 12)"] {
            #expect(!code.contains(forbidden), "Composer.swift has \(forbidden)")
        }
    }
}
