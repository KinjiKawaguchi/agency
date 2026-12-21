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

    static let exceptions: [Exception] = traps + indexReads

    /// The lines that end the app in no way the code can reach, or that are not the app.
    private static let traps: [Exception] = [
        Exception(
            file: "scripts/make-icon.swift", kind: "exit", snippet: "exit(status)",
            why: "a command-line tool of the repository that draws the app icon: it says what failed and ends with a status, and it is not part of the app"
        ),
        Exception(
            file: "Shared/Native/ForcedCrash.swift", kind: "fatalError", snippet: "fatalError(",
            why: "inside `#if DEBUG` (`ForcedCrashGuardTests` checks it) and only when the launch argument `-AgencyForceCrash` asks: a debug build ends itself on purpose so that a crash report can be followed to the node; a release build has no such line"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyProtocol/CanonicalJSON.swift", kind: "repeat count", snippet: "4 - hex.count",
            why: "`hex` is the hexadecimal text of one UTF-16 unit, at most four digits, so the count is 0 to 3"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyKit/Access/AccessHandoff.swift", kind: "repeat count", snippet: "(4 - base64.count % 4) % 4",
            why: "the remainder of a count by 4 is 0 to 3, so 4 less it is 1 to 4, and its own remainder by 4 is 0 to 3: the padding of Base64"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyKit/System/SystemCallback.swift", kind: "assumeIsolated", snippet: "MainActor.assumeIsolated",
            why: "the one place that enters the main actor from the system's callback, and only on the main queue: on it already (`isOnMainQueue`) or inside `DispatchQueue.main.sync`, which is the main queue by what it says (`SystemCallbackGuardTests`)"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyProtocol/PeerText.swift", kind: "removeFirst/removeLast", snippet: "kept.removeLast()",
            why: "inside `while let last = kept.last`, so the list is not empty"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Desk/DeskReply.swift", kind: "removeFirst/removeLast", snippet: "scalars.removeLast()",
            why: "inside `while let last = scalars.last`, so the list is not empty"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Metrics/ClientTelemetry.swift", kind: "removeFirst/removeLast", snippet: "waiting.removeFirst(waiting.count - Self.maxWaiting)",
            why: "behind `waiting.count > Self.maxWaiting`, so the count to remove is 1 to the list's size"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Metrics/ClientTelemetry.swift", kind: "removeFirst/removeLast", snippet: "waiting.removeFirst(report.samples.count)",
            why: "`report` is `TelemetryReport.fitting(waiting)`, a front part of `waiting` (at most its size), made earlier in the same function with nothing that suspends between"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Diagnostics/DiagnosticReporter.swift", kind: "removeFirst/removeLast", snippet: "waiting.removeFirst(min(count, waiting.count))",
            why: "the count is cut to the list's size"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Inbox/DeskKeys.swift", kind: "Character(String)", snippet: "Character(String(index + 1))",
            why: "`index` is in 0 to 8 (`(0..<pickable).contains(index)` on the same line), so `index + 1` is one digit and its text one character"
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
        #expect(kinds("let a = table[key]!") == ["force unwrap"])
        #expect(kinds("private var session: URLSession!") == ["force unwrap"], "an implicitly unwrapped type traps at each use")
        #expect(kinds("func f(_ navigation: WKNavigation!) {}") == ["force unwrap"])
        #expect(kinds("guard ok else { fatalError(\"no\") }") == ["fatalError"])
        #expect(kinds("precondition(x > 0)") == ["precondition"])
        #expect(kinds("preconditionFailure(\"no\")") == ["precondition"])
        #expect(kinds("assert(x)") == ["assert"])
        #expect(kinds("exit(1)") == ["exit"])
        #expect(kinds("let a = unsafeBitCast(x, to: Int.self)") == ["unchecked"])
        #expect(kinds("unowned let owner: Owner") == ["unchecked"])
        #expect(kinds("let a = String(repeating: \"0\", count: places - used)") == ["repeat count"])
        #expect(kinds("let a = Array(repeating: 0, count: size-1)") == ["repeat count"], "a subtraction with no spaces is one too")
        #expect(kinds("let a = String(repeating: \"=\", count: (4 - n % 4) % 4)") == ["repeat count"])
        #expect(kinds("return MainActor.assumeIsolated { work() }") == ["assumeIsolated"])
        #expect(kinds("dispatchPrecondition(condition: .onQueue(.main))") == ["assumeIsolated"])
        #expect(kinds("list.removeFirst()") == ["removeFirst/removeLast"])
        #expect(kinds("list.removeFirst(count - limit)") == ["removeFirst/removeLast"])
        #expect(kinds("let last = list.removeLast()") == ["removeFirst/removeLast"])
        #expect(kinds("let key = Character(String(index + 1))") == ["Character(String)"])
        #expect(kinds("let a = parts[0]") == ["index"] && kinds("let a = parts[12]") == ["index"] && kinds("use(parts[ 1 ])") == ["index"])
        #expect(kinds("let a = bytes[1...30]") == ["index"] && kinds("let a = bytes[32...]") == ["index"] && kinds("let a = bytes[2..<4]") == ["index"] && kinds("let a = bytes[..<32]") == ["index"])
        #expect(kinds("let a = hours[hours.count - 1]") == ["index"] && kinds("let a = list.items[list.items.count-2]") == ["index"])
        #expect(kinds("let a = f(x)[0]") == ["index"] && kinds("let a = grid[0][1]") == ["index"], "a line is a finding once, however many reads it has")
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
        #expect(kinds("let a = [0]; let b = f([1]); let c = x ?? [2]; return [3]").isEmpty, "an array written out is no read")
        #expect(kinds("let a = parts[index]; let b = table[\"key\"]; let c = list[i + 1]; let d = list[n.count]").isEmpty, "a read by a name is not found")
        #expect(kinds("let a = bytes[...]").isEmpty, "the whole range is no read past anything")
        #expect(kinds("let a: [UInt8] = []; let b = [Int](repeating: 0, count: 3)").isEmpty && kinds("// let a = parts[0]").isEmpty && kinds("let note = \"parts[0]\"").isEmpty)
        #expect(kinds("let mark = \"!\" + other").isEmpty)
        #expect(kinds("let a = Array(repeating: 0, count: size)").isEmpty && kinds("let a = String(repeating: \"-\", count: 3)").isEmpty && kinds("let a = String(repeating: \"=\", count: -1)").isEmpty)
        #expect(kinds("let a = String(repeating: \"0\", count: places) + rest - other").isEmpty, "a subtraction after the count's own parenthesis is not the count's")
        #expect(kinds("list.removeAll(); let a = list.popLast(); let b = list.dropFirst(2)").isEmpty)
        #expect(kinds("let a = Character(scalar); let b = Character(\"a\")").isEmpty)
        #expect(kinds("// list.removeFirst() and MainActor.assumeIsolated").isEmpty)
        #expect(kinds("let note = \"removeLast( and Character(String(\"").isEmpty)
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
