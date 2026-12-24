import Foundation
import Testing

/// The owner's two corners (agency#1538, "Corners"): what is pressed or typed on one line is fully round (`Theme.controlCorner`), what holds more has 20 points
/// (`Theme.panelCorner`). The views are not drawn on Linux, so the sources are read here; `FlatStyleSnapshotTests` reads the pixels on a Mac.
@Suite("Corners are round controls and 20 point panels")
struct RoundCornersGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// Every Swift source of the app's own code, with its path and its code (the comments' lines dropped).
    static let sources: [(path: String, code: String)] = ["AgencyKit/Sources/AgencyUI", "Shared", "App", "Mac"].flatMap { folder -> [(String, String)] in
        let url = root().appendingPathComponent(folder)
        guard let files = FileManager.default.enumerator(at: url, includingPropertiesForKeys: nil) else { return [] }
        return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }.compactMap { file in
            (try? String(contentsOf: file, encoding: .utf8)).map { (file.path.replacingOccurrences(of: root().path + "/", with: ""), TicketsScreenGuardTests.code($0)) }
        }
    }

    /// What no source says: a radius of the old two, a radius written as a number, the system's square-cornered field.
    static let forbidden: [(spelling: String, why: String)] = [
        (#"Theme\.corner\b"#, "the one small radius is gone: a control is Theme.controlCorner, a panel Theme.panelCorner"),
        (#"Theme\.tagCorner"#, "a tag is a control"),
        (#"cornerRadius:\s*[0-9]"#, "a radius is a token, never a number"),
        (#"\.cornerRadius\("#, "a radius is a token, never a number"),
        (#"\.roundedBorder"#, "a field of one line is a capsule (roundField), not the system's square border"),
    ]

    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.flatMap { source in
            forbidden.filter { source.code.range(of: $0.spelling, options: .regularExpression) != nil }.map { "\(source.path): \($0.why)" }
        }
    }

    @Test("no source uses a radius of the old two or one written as a number")
    func noOldRadius() {
        #expect(Self.offenders(in: Self.sources).isEmpty, Comment(rawValue: Self.offenders(in: Self.sources).joined(separator: "\n")))
    }

    @Test("a file that sets a sheet's size gives the sheet its corners and its round buttons")
    func sheetsAreRound() {
        let sheets = Self.sources.filter { $0.code.contains(".presentationDetents(") }
        #expect(sheets.count == 12, "the sheets of the app (the approval of a held change is the twelfth): \(sheets.map(\.path))")
        for sheet in sheets {
            let detents = sheet.code.components(separatedBy: ".presentationDetents(").count - 1
            let rounds = sheet.code.components(separatedBy: ".roundSheet()").count - 1
            #expect(detents == rounds, "\(sheet.path) has \(detents) sheets and \(rounds) round ones")
        }
    }

    @Test("each window's root carries the round buttons, and the one-line setup field is a capsule")
    func rootsAreRound() {
        let files = Dictionary(uniqueKeysWithValues: Self.sources.map { ($0.path, $0.code) })
        for root in ["App/RootView.swift", "Mac/MacRootView.swift"] {
            #expect((files[root] ?? "").contains(".roundControls()"), "\(root) makes every bordered button a capsule")
        }
        #expect((files["Shared/SetupView.swift"] ?? "").contains(".roundField(focused: $isFieldFocused)"), "the address field is a capsule, and pressing anywhere in it focuses it")
        let round = files["AgencyKit/Sources/AgencyUI/RoundControls.swift"] ?? ""
        for (code, why) in [
            ("buttonBorderShape(.capsule)", "a bordered button is a capsule"),
            ("presentationCornerRadius(Theme.panelCorner)", "a sheet has the panel corner"),
            (".background(Theme.card, in: Theme.controlCorner)", "a field is a capsule"),
            (".overlay(Theme.controlCorner.stroke(Theme.hairline).drawingGroup())", "with its hairline, drawn on a layer of its own"),
            (".contentShape(Theme.controlCorner) .onTapGesture { focused.wrappedValue = true }", "a press anywhere in it focuses the field, which a plain field does only where its text is"),
        ] {
            #expect(round.contains(code), "\(why)")
        }
    }

    @Test("the composer's field is cut to the panel's corner, so that the editor's square surface does not stand outside the curve")
    func composerFieldIsClipped() {
        let composer = Self.sources.first { $0.path == "AgencyKit/Sources/AgencyUI/Talk/Composer.swift" }?.code ?? ""
        #expect(composer.contains("TextEditor(text: $store.draft)"), "the guard has the field to hold to")
        let clip = composer.range(of: ".clipShape(RoundedRectangle(cornerRadius: Theme.panelCorner))")
        let background = composer.range(of: ".background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))")
        #expect(clip != nil && background != nil && clip!.lowerBound < background!.lowerBound, "the editor is clipped before its fill is drawn behind it")
    }

    @Test("the scan names an old radius and a number, and not a token or a comment")
    func scanWorks() {
        #expect(Self.offenders(in: [("A.swift", "x.background(c, in: RoundedRectangle(cornerRadius: Theme.corner))")]).count == 1)
        #expect(Self.offenders(in: [("B.swift", "x.clipShape(RoundedRectangle(cornerRadius: 14))")]).count == 1)
        #expect(Self.offenders(in: [("C.swift", "x.textFieldStyle(.roundedBorder)")]).count == 1)
        #expect(Self.offenders(in: [("D.swift", "x.background(c, in: RoundedRectangle(cornerRadius: Theme.panelCorner))")]).isEmpty)
        #expect(Self.offenders(in: [("E.swift", "x.background(c, in: Theme.controlCorner)")]).isEmpty)
        #expect(Self.offenders(in: [("F.swift", TicketsScreenGuardTests.code("// cornerRadius: 12 and Theme.corner"))]).isEmpty)
    }
}
