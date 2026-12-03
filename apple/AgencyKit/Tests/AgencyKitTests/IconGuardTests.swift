import Foundation
import Testing

/// The owner's icon set is drawn from the sheet's own data and nothing else (agency#1538): no SF Symbol stands in for one of its drawings in the icon views, an icon-only button
/// says its word (the glossary's, the web's) to VoiceOver and the pointer, a state mark says its word, and the four icons that are drawn and not adopted (a decision, a comment, a
/// re-send, a discard) are never used: those stay word buttons. The views are not drawn on Linux, so the source is read here, as `FlatThemeGuardTests` does.
@Suite("The icons are the owner's")
struct IconGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static let iconView = "AgencyKit/Sources/AgencyUI/Icons/Icon.swift"
    private static let folders = ["AgencyKit/Sources/AgencyUI", "Shared", "App", "Mac"]

    private static func code(_ path: String) -> String {
        TicketsScreenGuardTests.code((try? String(contentsOf: root().appendingPathComponent(path), encoding: .utf8)) ?? "")
    }

    /// Every Swift source of the app's folders, comment lines left out, by path.
    static func sources() -> [(path: String, code: String)] {
        folders.flatMap { folder -> [(String, String)] in
            guard let files = FileManager.default.enumerator(at: root().appendingPathComponent(folder), includingPropertiesForKeys: nil) else { return [] }
            return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }.compactMap { file in
                (try? String(contentsOf: file, encoding: .utf8)).map { (file.path.replacingOccurrences(of: root().path + "/", with: ""), TicketsScreenGuardTests.code($0)) }
            }
        }
    }

    /// The lines that name an icon that is not adopted: an `Icon(` or `IconButton(` or `MarkedIcon(` given `.seal`, `.comment`, `.resend` or `.discard`.
    static func notAdoptedUses(in sources: [(path: String, code: String)]) -> [String] {
        let pattern = #"\b(Icon|IconButton|MarkedIcon)\((name: )?\.(seal|comment|resend|discard)\b"#
        return sources.filter { $0.code.range(of: pattern, options: .regularExpression) != nil }.map(\.path)
    }

    static let required: [(code: String, why: String)] = [
        (".accessibilityLabel(word ?? Ja.Icon.word(name))", "an icon-only button says its word to VoiceOver, or the one it is given when it does one of two things"),
        (".help(word ?? Ja.Icon.word(name))", "and shows it to the pointer"),
        (".frame(width: 44, height: 44)", "the touch target is 44 points"),
        (".accessibilityLabel(Ja.Icon.word(state))", "a state mark says its word: never colour alone"),
        ("private var tint: Color { state == .working ? .green : .secondary }", "working is green, the other two are plain"),
        (".opacity(state == .away ? 0.5 : 1)", "a not running person or agent is drawn at half strength"),
        ("lineCap: part.hasRoundEnds ? .round : .butt", "the line's ends are the sheet's"),
        (".accessibilityHidden(true)", "an icon alone is decoration"),
    ]

    static func missing(_ code: String) -> [String] { required.filter { !code.contains($0.code) }.map(\.why) }

    @Test("the icon views say their words and are drawn from the sheet, with no SF Symbol")
    func iconViews() {
        let code = Self.code(Self.iconView)
        #expect(Self.missing(code).isEmpty, "\(Self.missing(code))")
        #expect(!code.contains("systemName"), "no SF Symbol stands in for a drawing of the sheet")
        #expect(code.contains("IconSheet.drawing("), "the drawings are the sheet's")
    }

    @Test("an icon that is drawn and not adopted is never used")
    func notAdoptedNeverUsed() {
        #expect(Self.notAdoptedUses(in: Self.sources()).isEmpty, "\(Self.notAdoptedUses(in: Self.sources()))")
    }

    @Test("the scan names a not adopted icon and what is missing, and not an adopted one")
    func scanSees() {
        #expect(Self.notAdoptedUses(in: [("A.swift", "IconButton(name: .discard) {}")]) == ["A.swift"])
        #expect(Self.notAdoptedUses(in: [("B.swift", "Icon(.seal, size: 30)")]) == ["B.swift"])
        #expect(Self.notAdoptedUses(in: [("C.swift", "Icon(.search) IconButton(name: .send) {}")]).isEmpty)
        #expect(Self.notAdoptedUses(in: [("D.swift", TicketsScreenGuardTests.code("// Icon(.seal)"))]).isEmpty)
        #expect(Self.missing("").count == Self.required.count)
        #expect(Self.missing(Self.required.map(\.code).joined(separator: " ")).isEmpty)
    }
}
