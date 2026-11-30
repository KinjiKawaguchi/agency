import Foundation
import Testing

/// What the screens say is Japanese and in the glossary's words (agency#1102). The first screen and the prompt are in the app target, which no test compiles, and a
/// word the glossary does not allow on a screen can be typed into any wording file, so the sources are read here, as `ChartFocusGuardTests` does.
@Suite("The app's screens use Japanese and the glossary's words")
struct JapaneseScreensGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/SetupView.swift", "Text(Ja.Setup.prompt)", "the first screen says what to enter in Japanese"),
        ("Shared/SetupView.swift", "TextField(Ja.Setup.example, text: $input)", "the example address comes from the wording"),
        ("Shared/SetupView.swift", "Button(Ja.Setup.connect, action: connect)", "the button is in Japanese"),
        ("Shared/SetupView.swift", "errorMessage = Ja.Setup.problem(error)", "a refused address is said in Japanese"),
        ("Shared/Native/HomeNodeSwitcherSections.swift", "problem = Ja.Setup.problem(error)", "the sheet that adds a home node says a refused address in Japanese too"),
        ("Shared/Push/PushPromptAlert.swift", "content.alert(Ja.PushPrompt.title, isPresented: $push.isShowingPrompt) {", "the prompt's title is in Japanese"),
        ("Shared/Push/PushPromptAlert.swift", "Button(Ja.PushPrompt.turnOn) { push.acceptPrompt() }", "and its two answers"),
        ("Shared/Push/PushPromptAlert.swift", "Button(Ja.PushPrompt.notNow, role: .cancel) { push.deferPrompt() }", "and its two answers"),
        ("Shared/Push/PushPromptAlert.swift", "Text(Ja.PushPrompt.message)", "and its message"),
    ]

    /// Literal English the first screen and the prompt had, which must not come back.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("Shared/SetupView.swift", "\"Connect\"", "an English button"),
        ("Shared/SetupView.swift", "Enter the address", "an English sentence"),
        ("Shared/SetupView.swift", "extension HomeNodeURLError", "the reasons are in `Ja.Setup.problem`, not in the screen"),
        ("Shared/Native/HomeNodeSwitcherSections.swift", "HomeNodeURLError.invalid.message", "the English message of before"),
        ("Shared/Push/PushPromptAlert.swift", "\"Get notified?\"", "an English title"),
        ("Shared/Push/PushPromptAlert.swift", "\"Turn on\"", "an English answer"),
        ("Shared/Push/PushPromptAlert.swift", "\"Not now\"", "an English answer"),
        ("AgencyKit/Sources/AgencyWidget/WidgetWording.swift", "保存されません", "保存 is the node's word (保存済み・未配達); what the app keeps on the device is 「この端末に残す」"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func found(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("the first screen and the prompt take their words from the wording files, and no English of before is left")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file) + Self.forbidden.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
        #expect(Self.found(in: files).isEmpty, Comment(rawValue: Self.found(in: files).joined(separator: "\n")))
    }

    /// Wording files whose ハーネス is the web's own wording, letter for letter: a test reads the web's Japanese dictionary and fails when the app's words differ, so
    /// they change together with `web/src/i18n/ja` (`tickets.ts` and `desk.ts`), and no sooner. No other file may say it, and no more of it may be added; fewer is
    /// always allowed, so the change that takes them out does not have to land after or before this test.
    static let harnessWordsThatFollowTheWeb: [String: Int] = ["JaTickets.swift": 1, "JaPriority.swift": 1]

    /// The harness has no Japanese name in the glossary, and a term with none is not shown to people: no wording file says ハーネス, but the two the web still says.
    @Test("no wording file of the app says ハーネス, a word the glossary does not give a screen, beyond the two the web's dictionary still says")
    func noHarnessOnAScreen() throws {
        let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyModel/Wording")
        let files = try FileManager.default.contentsOfDirectory(atPath: directory.path).filter { $0.hasSuffix(".swift") }
        #expect(files.count > 20, "the scan reads the wording files")
        for file in files {
            let code = TicketsScreenGuardTests.code(try String(contentsOf: directory.appendingPathComponent(file), encoding: .utf8))
            let count = code.components(separatedBy: "ハーネス").count - 1
            #expect(count <= Self.harnessWordsThatFollowTheWeb[file, default: 0], Comment(rawValue: "\(file) says ハーネス \(count) times"))
        }
        let widget = try Self.read("AgencyKit/Sources/AgencyWidget/WidgetWording.swift")
        #expect(!widget.contains("ハーネス"))
    }

    @Test("the scan sees a missing line, an English line that came back, and ハーネス, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty && Self.found(in: complete).isEmpty)
        for line in Self.required {
            var without = complete
            without[line.file] = complete[line.file]?.replacingOccurrences(of: line.code, with: "")
            #expect(Self.missing(in: without).count >= 1, Comment(rawValue: "removing \(line.code) is seen"))
        }
        for line in Self.forbidden {
            #expect(Self.found(in: [line.file: TicketsScreenGuardTests.code("let x = \(line.code)")]).count == 1, Comment(rawValue: "\(line.code) is seen"))
            #expect(Self.found(in: [line.file: TicketsScreenGuardTests.code("// \(line.code)")]).isEmpty, Comment(rawValue: "a comment is not \(line.code)"))
        }
    }
}
