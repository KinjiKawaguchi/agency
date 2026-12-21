import Foundation
import Testing

/// No line of the app's own code can end the app with a trap: no `try!`, `as!`, forced unwrap, `fatalError`, precondition, process exit or unchecked cast, in the package, the apps, the
/// widgets and the notification extension. A thing that cannot be read or made is an error the caller answers, never a crash under the owner's hand. A line that has to stay is
/// in `exceptions` with the reason it cannot trap, and an exception whose line is gone fails here too, so the list never holds more than the code does.
@Suite("Nothing in the app's code can trap")
struct NoTrapGuardTests {
    /// A trap that stays, found by the file, the kind and a piece of the line, with why it cannot happen or why it is not the app.
    struct Exception {
        let file: String
        let kind: String
        let snippet: String
        let why: String
    }

    static let exceptions: [Exception] = [
        Exception(
            file: "scripts/make-icon.swift", kind: "exit", snippet: "exit(status)",
            why: "a command-line tool of the repository that draws the app icon: it says what failed and ends with a status, and it is not part of the app"
        ),
        Exception(
            file: "Shared/Native/ForcedCrash.swift", kind: "fatalError", snippet: "fatalError(",
            why: "inside `#if DEBUG` (`ForcedCrashGuardTests` checks it) and only when the launch argument `-AgencyForceCrash` asks: a debug build ends itself on purpose so that a crash report can be followed to the node; a release build has no such line"
        ),
    ]

    /// The folders of Swift that is built into something the owner runs, and the tools that make its icon.
    static let folders = ["AgencyKit/Sources", "App", "Shared", "Mac", "NotificationService", "Widgets", "scripts"]

    static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    static func sources(under root: URL) throws -> [String: String] {
        var files: [String: String] = [:]
        for folder in folders {
            let base = root.appendingPathComponent(folder)
            guard let walker = FileManager.default.enumerator(at: base, includingPropertiesForKeys: nil) else { continue }
            for case let url as URL in walker where url.pathExtension == "swift" && !url.path.contains("/.build/") {
                files[String(url.path.dropFirst(root.path.count + 1))] = try String(contentsOf: url, encoding: .utf8)
            }
        }
        return files
    }

    static func found(in files: [String: String]) -> [NoTrapScanner.Finding] {
        files.keys.sorted().flatMap { NoTrapScanner.findings(in: files[$0] ?? "", file: $0) }
    }

    static func isExcused(_ finding: NoTrapScanner.Finding, by exceptions: [Exception]) -> Bool {
        exceptions.contains { $0.file == finding.file && $0.kind == finding.kind && finding.text.contains($0.snippet) }
    }

    @Test("no line of the app's code traps, but the ones listed with their reason")
    func nothingTraps() throws {
        let files = try Self.sources(under: Self.root())
        #expect(files.count > 300, "the scan reads the sources (read \(files.count))")
        let loose = Self.found(in: files).filter { !Self.isExcused($0, by: Self.exceptions) }
        #expect(loose.isEmpty, Comment(rawValue: loose.map { "\($0.file):\($0.line): \($0.kind): \($0.text)" }.joined(separator: "\n")))
    }

    @Test("an exception has a reason, and a line that is gone takes its exception with it")
    func exceptionsAreLive() throws {
        let found = Self.found(in: try Self.sources(under: Self.root()))
        for exception in Self.exceptions {
            #expect(!exception.why.isEmpty, "\(exception.file): an exception needs its reason")
            #expect(found.contains { Self.isExcused($0, by: [exception]) }, "\(exception.file): \(exception.kind) \(exception.snippet) is not in the code any more: delete the exception")
        }
    }

    private func kinds(_ source: String) -> [String] { NoTrapScanner.findings(in: source, file: "x.swift").map(\.kind) }

    @Test("the scan sees each way to trap, in a line of its own")
    func scanSees() {
        #expect(kinds("let a = try! make()") == ["try!"])
        #expect(kinds("let a = value as! Int") == ["as!"])
        #expect(kinds("let a = url!") == ["force unwrap"])
        #expect(kinds("let a = list.first!.name") == ["force unwrap"])
        #expect(kinds("let a = f()!") == ["force unwrap"])
        #expect(kinds("let a = table[0]!") == ["force unwrap"])
        #expect(kinds("private var session: URLSession!") == ["force unwrap"], "an implicitly unwrapped type traps at each use")
        #expect(kinds("func f(_ navigation: WKNavigation!) {}") == ["force unwrap"])
        #expect(kinds("guard ok else { fatalError(\"no\") }") == ["fatalError"])
        #expect(kinds("precondition(x > 0)") == ["precondition"])
        #expect(kinds("preconditionFailure(\"no\")") == ["precondition"])
        #expect(kinds("assert(x)") == ["assert"])
        #expect(kinds("exit(1)") == ["exit"])
        #expect(kinds("let a = unsafeBitCast(x, to: Int.self)") == ["unchecked"])
        #expect(kinds("unowned let owner: Owner") == ["unchecked"])
    }

    @Test("the scan does not take for a trap what is not one")
    func scanIgnores() {
        #expect(kinds("if !ready { return }").isEmpty)
        #expect(kinds("if a != b { return }").isEmpty)
        #expect(kinds("if a!=b { return }").isEmpty)
        #expect(kinds("let ok = !list.isEmpty && !other").isEmpty)
        #expect(kinds("let a = try? make()").isEmpty)
        #expect(kinds("let a = value as? Int").isEmpty)
        #expect(kinds("let a = try await make()").isEmpty)
        #expect(kinds("guard try !decodeNil(forKey: key) else { return nil }").isEmpty, "a `!` that negates what `try` covers is no `try!`")
        #expect(kinds("let a = x ?? y").isEmpty)
        #expect(kinds("// let a = try! make()").isEmpty)
        #expect(kinds("/* url! */ let a = 1").isEmpty)
        #expect(kinds("let note = \"never use try! or url!\"").isEmpty)
        #expect(kinds("let note = #\"as! and fatalError(\"#").isEmpty)
        #expect(kinds("let a = \"\"\"\nfatalError and x!\n\"\"\"").isEmpty)
        #expect(kinds("let canvas = 1").isEmpty)
        #expect(kinds("let mark = \"!\" + other").isEmpty)
    }

    @Test("the code inside a string's interpolation is code, and the text around it is not")
    func interpolation() {
        #expect(kinds("let a = \"value: \\(url!)\"") == ["force unwrap"])
        #expect(kinds("let a = \"value: \\(try! make()) and fatalError\"") == ["try!"])
        #expect(kinds("let a = \"\\(f(x)) \\(g(\"inner!\"))\"").isEmpty)
        #expect(kinds("let a = \"ends\"\nlet b = x!") == ["force unwrap"], "a string that ended does not blank the next line")
        #expect(NoTrapScanner.findings(in: "let a = 1\nlet b = try! make()", file: "x.swift").map(\.line) == [2])
    }

    @Test("an exception frees the line it names, and no other kind or file")
    func exceptionsAreExact() {
        let finding = NoTrapScanner.Finding(file: "scripts/a.swift", line: 3, kind: "exit", text: "exit(1)")
        let exception = Exception(file: "scripts/a.swift", kind: "exit", snippet: "exit(1)", why: "a tool")
        #expect(Self.isExcused(finding, by: [exception]))
        #expect(!Self.isExcused(NoTrapScanner.Finding(file: "scripts/b.swift", line: 3, kind: "exit", text: "exit(1)"), by: [exception]), "another file")
        #expect(!Self.isExcused(NoTrapScanner.Finding(file: "scripts/a.swift", line: 3, kind: "fatalError", text: "exit(1)"), by: [exception]), "another kind")
        #expect(!Self.isExcused(NoTrapScanner.Finding(file: "scripts/a.swift", line: 3, kind: "exit", text: "exit(2)"), by: [exception]), "another line")
    }
}
