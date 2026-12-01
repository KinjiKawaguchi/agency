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
        ("AgencyKit/Sources/AgencyWidget/WidgetWording.swift", "保存されません", "保存 is the node's word (保存済み・未配達); what the app keeps for the widget is 「ウィジェットのデータに残す」"),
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

    /// The harness has no Japanese name in the glossary, and a term with none is not shown to people: no wording file says ハーネス.
    @Test("no wording file of the app says ハーネス, a word the glossary does not give a screen")
    func noHarnessOnAScreen() throws {
        let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyModel/Wording")
        let files = try FileManager.default.contentsOfDirectory(atPath: directory.path).filter { $0.hasSuffix(".swift") }
        #expect(files.count > 20, "the scan reads the wording files")
        for file in files {
            let code = TicketsScreenGuardTests.code(try String(contentsOf: directory.appendingPathComponent(file), encoding: .utf8))
            #expect(!code.contains("ハーネス"), Comment(rawValue: "\(file) says ハーネス"))
        }
        let widget = try Self.read("AgencyKit/Sources/AgencyWidget/WidgetWording.swift")
        #expect(!widget.contains("ハーネス"))
    }

    /// Words the owner ruled out (docs/glossary.md, "Do not use"): a device is named by what it is, the browser or the app (not 端末); the key that signs the org is
    /// 組織の鍵 (not ルートキー); the inbox is the inbox (not 机). No text a person reads says one: the wording files, the screens' own strings, the push notice, the localized
    /// strings and the permission texts in `project.yml`, where a sentence is written again and can drift from the strings file.
    static let ruledOut = ["端末", "ルートキー", "机"]

    @Test("no text the app shows says a word the owner ruled out")
    func noRuledOutWordOnAScreen() throws {
        var texts: [String: String] = [:]
        let wording = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyModel/Wording")
        for file in try FileManager.default.contentsOfDirectory(atPath: wording.path).filter({ $0.hasSuffix(".swift") }) {
            texts["Wording/\(file)"] = TicketsScreenGuardTests.code(try String(contentsOf: wording.appendingPathComponent(file), encoding: .utf8))
        }
        texts["WidgetWording.swift"] = try Self.read("AgencyKit/Sources/AgencyWidget/WidgetWording.swift")
        texts["PushNotice.swift"] = try Self.read("AgencyKit/Sources/AgencyKit/Push/PushNotice.swift")
        for path in ["Shared/ja.lproj/Localizable.strings", "Shared/ja.lproj/InfoPlist.strings", "project.yml"] {
            texts[path] = try String(contentsOf: Self.rootURL().appendingPathComponent(path), encoding: .utf8)
        }
        let shared = Self.rootURL().appendingPathComponent("Shared")
        for case let url as URL in FileManager.default.enumerator(at: shared, includingPropertiesForKeys: nil)! where url.pathExtension == "swift" {
            texts["Shared/\(url.lastPathComponent)"] = TicketsScreenGuardTests.code(try String(contentsOf: url, encoding: .utf8))
        }
        #expect(texts.count > 30, "the scan reads the wording files, the screens and the strings")
        for (name, text) in texts.sorted(by: { $0.key < $1.key }) {
            for word in Self.ruledOut { #expect(!text.contains(word), Comment(rawValue: "\(name) says \(word)")) }
        }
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
