import Foundation
import Testing

/// A callback of the system reaches the app on a thread of its own, and a closure of a main-actor type that is handed to the system as it is ends the app at its first call from
/// another thread (agency#2227, a tap on a notification; the handlers of a background task and of its expiry were the same). So the app registers nothing with the system itself: every
/// handler is made by `SystemCallback`, whose closures belong to no actor, and this reads the sources for a registration that is not. The app targets are not
/// compiled on Linux, so the text is what is read, with the comments and the text of strings blanked as `NoTrapScanner` does.
@Suite("Every callback of the system enters through SystemCallback")
struct SystemCallbackGuardTests {
    struct Finding: Equatable {
        let file: String
        let kind: String
        /// The statement from the match on, as far as the next 400 characters of code.
        let window: String
    }

    /// A way of being called by the system, and what has to follow it for the callback to come in through `SystemCallback`; `nil` when no use of it is allowed outside
    /// `SystemCallback` itself.
    struct Rule {
        let kind: String
        let pattern: String
        let needs: [String]?
    }

    static let rules = [
        Rule(kind: "background task handler", pattern: #"\.register\(forTaskWithIdentifier"#, needs: ["SystemCallback.toMain"]),
        Rule(kind: "expiry handler", pattern: #"\bexpirationHandler\s*="#, needs: ["SystemCallback.toMain"]),
        Rule(
            kind: "web authentication session", pattern: #"\bASWebAuthenticationSession(?:\.init)?\( ?url:"#,
            needs: ["completionHandler: SystemCallback."]
        ),
        Rule(kind: "observer", pattern: #"\baddObserver\(forName"#, needs: nil),
        Rule(kind: "assumed isolation", pattern: #"\bassumeIsolated\b"#, needs: nil),
        Rule(kind: "main queue", pattern: #"\bDispatchQueue\.main\b"#, needs: nil),
        Rule(kind: "metrics subscriber", pattern: #"\bfunc didReceive\(_ payloads: \[MX(?:Metric|Diagnostic)Payload\]\)"#, needs: ["SystemCallback."]),
        Rule(kind: "nonisolated", pattern: #"\bnonisolated\b(?!\s*\(unsafe\))"#, needs: ["SystemCallback.", "NotificationTapDelivery.deliver("]),
    ]

    /// Where the entry itself is made: the only file that may use what the rules refuse.
    static let entry = "AgencyKit/Sources/AgencyKit/System/SystemCallback.swift"

    /// A use that stays, found by the file, the kind and a piece of the statement, with why the system cannot end the app by it.
    struct Exception {
        let file: String
        let kind: String
        let snippet: String
        let why: String
    }

    static let exceptions: [Exception] = [
        Exception(
            file: "App/Push/AppDelegate.swift", kind: "nonisolated", snippet: "willPresent notification",
            why: "the handler is called with a constant, and the notification centre allows it from any thread; no state of the app is touched"
        ),
        Exception(
            file: "Mac/Push/MacAppDelegate.swift", kind: "nonisolated", snippet: "willPresent notification",
            why: "the handler is called with a constant, and the notification centre allows it from any thread; no state of the app is touched"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/Metrics/NodeSpeedStore.swift", kind: "nonisolated", snippet: "nonisolated static let noReason",
            why: "not a callback: a constant empty string that the main-actor store reads, so any thread may read it and no state of the app is touched"
        ),
        Exception(
            file: "Shared/Push/BadgeKeeper.swift", kind: "nonisolated", snippet: "showOnIcon",
            why: "not a callback: a helper that starts one task and touches no state of the app, so any thread may call it"
        ),
        Exception(
            file: "AgencyKit/Sources/AgencyModel/UnitBudgets/TeamSpendStore.swift", kind: "nonisolated", snippet: "nonisolated static func fetch",
            why: "not a callback: one read of a team's budget that the store starts in a task group, so that the reads of the teams run side by side; it touches no state of the store or the app"
        ),
    ]

    static func findings(in source: String, file: String) -> [Finding] {
        let code = NoTrapScanner.blankedCode(of: source).split(whereSeparator: \.isWhitespace).joined(separator: " ")
        var found: [Finding] = []
        for rule in rules {
            guard let expression = try? NSRegularExpression(pattern: rule.pattern) else { continue }
            for match in expression.matches(in: code, range: NSRange(code.startIndex..., in: code)) {
                guard let range = Range(match.range, in: code) else { continue }
                let window = String(code[range.lowerBound...].prefix(400))
                if file == entry { continue }
                if let needs = rule.needs, needs.contains(where: { window.contains($0) }) { continue }
                found.append(Finding(file: file, kind: rule.kind, window: window))
            }
        }
        return found
    }

    static func isExcused(_ finding: Finding, by exceptions: [Exception]) -> Bool {
        exceptions.contains { $0.file == finding.file && $0.kind == finding.kind && finding.window.contains($0.snippet) }
    }

    @Test("no registration with the system is made but through SystemCallback, besides the ones listed with their reason")
    func everythingEntersThroughTheOnePlace() throws {
        let files = try NoTrapGuardTests.sources(under: NoTrapGuardTests.root()).filter { !$0.key.hasPrefix("scripts/") }
        #expect(files.count > 300, "the scan reads the sources (read \(files.count))")
        #expect(files[Self.entry] != nil, "the entry is where this expects it")
        let loose = files.keys.sorted().flatMap { Self.findings(in: files[$0] ?? "", file: $0) }.filter { !Self.isExcused($0, by: Self.exceptions) }
        #expect(loose.isEmpty, Comment(rawValue: loose.map { "\($0.file): \($0.kind): \($0.window.prefix(120))" }.joined(separator: "\n")))
    }

    @Test("an exception has a reason, and a use that is gone takes its exception with it")
    func exceptionsAreLive() throws {
        let files = try NoTrapGuardTests.sources(under: NoTrapGuardTests.root())
        let found = files.keys.sorted().flatMap { Self.findings(in: files[$0] ?? "", file: $0) }
        for exception in Self.exceptions {
            #expect(!exception.why.isEmpty, "\(exception.file): an exception needs its reason")
            #expect(found.contains { Self.isExcused($0, by: [exception]) }, "\(exception.file): \(exception.kind) \(exception.snippet) is not in the code any more: delete the exception")
        }
    }

    private func kinds(_ source: String, file: String = "App/X.swift") -> [String] { Self.findings(in: source, file: file).map(\.kind) }

    @Test("the scan sees a handler registered on its own, and lets the one made by SystemCallback through")
    func scanSees() {
        #expect(kinds("BGTaskScheduler.shared.register(forTaskWithIdentifier: id, using: nil) { task in run(task) }") == ["background task handler"])
        #expect(kinds("BGTaskScheduler.shared.register(forTaskWithIdentifier: id, using: nil, launchHandler: SystemCallback.toMain { task in run(task) })").isEmpty)
        #expect(kinds("task.expirationHandler = { work.cancel() }") == ["expiry handler"])
        #expect(kinds("task.expirationHandler = SystemCallback.toMain { work.cancel() }").isEmpty)
        #expect(kinds("ASWebAuthenticationSession(url: u, callback: c) { url, error in done(url) }") == ["web authentication session"])
        #expect(kinds("ASWebAuthenticationSession.init(url: u, callbackURLScheme: s, completionHandler: { url, error in done(url) })") == ["web authentication session"])
        #expect(kinds("ASWebAuthenticationSession(\n    url: u, callback: c\n) { url, error in done(url) }") == ["web authentication session"])
        #expect(kinds("ASWebAuthenticationSession(url: u, callback: c, completionHandler: SystemCallback.anywhere { url, error in done(url) })").isEmpty)
        #expect(kinds("center.addObserver(forName: name, object: nil, queue: nil) { _ in act() }") == ["observer"])
        #expect(kinds("let w = MainActor.assumeIsolated { window }") == ["assumed isolation"])
        #expect(kinds("DispatchQueue.main.async { act() }") == ["main queue"])
        #expect(kinds("nonisolated func userNotificationCenter(_ c: C, didReceive r: R, withCompletionHandler h: @escaping @Sendable () -> Void) { handler() }") == ["nonisolated"])
        #expect(kinds("nonisolated func userNotificationCenter(_ c: C, didReceive r: R, withCompletionHandler h: @escaping () -> Void) { NotificationTapDelivery.deliver(tap, open: o, finish: h) }").isEmpty)
        #expect(kinds("nonisolated(unsafe) var cache = 1").isEmpty, "an unchecked variable is not a callback")
        #expect(kinds("func didReceive(_ payloads: [MXDiagnosticPayload]) { intake.take(payloads) }") == ["metrics subscriber"])
        #expect(kinds("func didReceive(_ payloads: [MXMetricPayload]) { act() }") == ["metrics subscriber"])
        #expect(kinds("func didReceive(_ payloads: [MXDiagnosticPayload]) { SystemCallback.hop { intake.take(payloads) } }").isEmpty)
    }

    @Test("a comment or the text of a string is not a registration, and SystemCallback itself may make them")
    func scanIgnores() {
        #expect(kinds("// center.addObserver(forName: name, object: nil, queue: nil) { _ in act() }").isEmpty)
        #expect(kinds("let note = \"MainActor.assumeIsolated and DispatchQueue.main\"").isEmpty)
        #expect(kinds("return DispatchQueue.main.sync { MainActor.assumeIsolated(work) }", file: Self.entry).isEmpty)
        #expect(kinds("return DispatchQueue.main.sync { MainActor.assumeIsolated(work) }", file: "Shared/Y.swift").sorted() == ["assumed isolation", "main queue"])
    }

    @Test("an exception frees the use it names, and no other kind or file")
    func exceptionsAreExact() {
        let finding = Finding(file: "App/a.swift", kind: "nonisolated", window: "nonisolated func willPresent notification handler()")
        let exception = Exception(file: "App/a.swift", kind: "nonisolated", snippet: "willPresent notification", why: "a constant")
        #expect(Self.isExcused(finding, by: [exception]))
        #expect(!Self.isExcused(Finding(file: "App/b.swift", kind: "nonisolated", window: finding.window), by: [exception]), "another file")
        #expect(!Self.isExcused(Finding(file: "App/a.swift", kind: "main queue", window: finding.window), by: [exception]), "another kind")
        #expect(!Self.isExcused(Finding(file: "App/a.swift", kind: "nonisolated", window: "nonisolated func didReceive response"), by: [exception]), "another statement")
    }
}
