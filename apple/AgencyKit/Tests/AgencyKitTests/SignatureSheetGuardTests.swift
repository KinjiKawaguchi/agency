import Foundation
import Testing

/// Every signature of the device's key is confirmed by the person at the time it is asked for. A context that lets an unlock from the last seconds stand in
/// for the confirmation would let a signature happen with no sheet, so the key's context must never be given a reuse duration; and a context that was
/// evaluated once stays unlocked until it is invalidated, so none may be kept and used again: the one `LAContext` of the app is made inside `signEach`, for
/// each call. No test on Linux compiles the app target, so the source is read here, as `TalkWiringGuardTests` does.
@Suite("A signature shows the sheet")
struct SignatureSheetGuardTests {
    private static let property = "AllowableReuseDuration"
    private static let directories = ["Shared", "App", "Mac", "Widgets", "NotificationService", "AgencyKit/Sources"]

    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// Every Swift source of the app, with the comments' lines left out.
    static func sources() -> [(path: String, code: String)] {
        let base = root()
        return directories.flatMap { directory -> [(String, String)] in
            let url = base.appendingPathComponent(directory)
            guard let files = FileManager.default.enumerator(at: url, includingPropertiesForKeys: nil) else { return [] }
            return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }.compactMap { file in
                (try? String(contentsOf: file, encoding: .utf8)).map { (file.path.replacingOccurrences(of: base.path + "/", with: ""), TicketsScreenGuardTests.code($0)) }
            }
        }
    }

    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.code.contains(property) }.map(\.path)
    }

    private static let signer = "Shared/Native/SecureEnclaveSigner.swift"
    /// Where the device's biometry is asked for (`Biometry.device`, for the words that name it): a context that is made there, asks what it can evaluate
    /// and confirms nothing, since the one that confirms is made in `signEach`.
    private static let platform = "Shared/Native/KeyProtection+Platform.swift"
    /// What the platform file is, in the scan's tests: a context that asks the biometry's name and nothing else.
    private static let platformReader = TicketsScreenGuardTests.code("""
    static var device: Biometry {
        let context = LAContext()
        _ = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
        return context.biometryType == .faceID ? .faceID : .none
    }
    """)
    private static let context = "LAContext"
    private static let freshContext = "let context = LAContext()"
    private static let handedContext = "authenticationContext: context)"
    private static let confirmation = "switch kind.confirmation { case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet] case .presence: [.privateKeyUsage, .userPresence] }"
    private static let keyMade = "SecAccessControlCreateWithFlags( nil, accessible(kind), confirmation(of: kind), &error )"

    /// The text between the braces of `signEach`, found by matching them: the function's own body and nothing declared after it.
    static func signEachBody(in code: String) -> String? {
        guard let start = code.range(of: "func signEach("), let open = code[start.upperBound...].firstIndex(of: "{") else { return nil }
        var depth = 0
        var at = open
        while at < code.endIndex {
            if code[at] == "{" { depth += 1 }
            if code[at] == "}" {
                depth -= 1
                if depth == 0 { return String(code[code.index(after: open)..<at]) }
            }
            at = code.index(after: at)
        }
        return nil
    }

    private static func mentions(_ word: String, in sources: [(path: String, code: String)]) -> [String] {
        sources.flatMap { source in source.code.components(separatedBy: word).dropFirst().map { _ in source.path } }
    }

    /// What is wrong with how the sources make and use the context: there is exactly one `LAContext` and it is `let context = LAContext()` inside the
    /// body of `signEach`; exactly one place hands a context to the key, and it hands that one. So every call has a context of its own that no earlier
    /// confirmation has unlocked.
    static func contextProblems(in sources: [(path: String, code: String)]) -> [String] {
        let made = mentions(context, in: sources).sorted()
        guard made == [platform, signer].sorted() else { return ["`\(context)` is mentioned in \(made), not once in \(signer) and once in \(platform)"] }
        if let reader = sources.first(where: { $0.path == platform })?.code, reader.contains(".evaluatePolicy(") || reader.contains("authenticationContext") {
            return ["the context of \(platform) only asks which biometry the device has: it confirms nothing and is handed to no key"]
        }
        let handed = mentions("authenticationContext:", in: sources)
        guard handed == [signer] else { return ["a context is handed to a key in \(handed), not once in \(signer)"] }
        guard let code = sources.first(where: { $0.path == signer })?.code, let body = signEachBody(in: code) else { return ["the signer has no `signEach`"] }
        var problems: [String] = []
        if !body.contains(freshContext) { problems.append("the context is not made by `\(freshContext)` inside `signEach`") }
        if !body.contains(handedContext) { problems.append("`signEach` does not hand the key `\(handedContext)`") }
        return problems
    }

    /// What is wrong with what the key asks of the person for each use: the flags that make the key ask, and that the key is made with them.
    static func accessControlProblems(in sources: [(path: String, code: String)]) -> [String] {
        guard let code = sources.first(where: { $0.path == signer })?.code else { return ["the signer is not read"] }
        var problems: [String] = []
        if !code.contains(confirmation) { problems.append("the key's flags are not `\(confirmation)`") }
        if mentions("SecAccessControlCreateWithFlags(", in: sources) != [signer] || !code.contains(keyMade) {
            problems.append("the key is not made by `\(keyMade)` in \(signer), once")
        }
        return problems
    }

    @Test("the one context of the app is made fresh inside signEach and handed to the key there, and none is kept to be used again")
    func freshContextOnly() {
        let problems = Self.contextProblems(in: Self.sources())
        #expect(problems.isEmpty, Comment(rawValue: problems.joined(separator: "\n")))
    }

    @Test("the key asks the person for each use: Face ID or the passcode, and Face ID alone only for a key made so")
    func keyAsks() {
        let problems = Self.accessControlProblems(in: Self.sources())
        #expect(problems.isEmpty, Comment(rawValue: problems.joined(separator: "\n")))
    }

    @Test("the scan sees a second context, a shared one, one made outside signEach or after it, none, and not a comment about one")
    func contextScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        let good = code("""
        func sign(_ text: Data) { }
        func signEach(_ texts: [Data]) {
            let context = LAContext()
            context.localizedReason = reason
            let key = try PrivateKey(dataRepresentation: handle, authenticationContext: context)
        }
        """)
        #expect(Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, good)]).isEmpty)
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, good), ("Shared/Other.swift", code("let other = LAContext()"))]).isEmpty, "a second context")
        let shared = code("""
        private static let shared = LAContext()
        func signEach(_ texts: [Data]) {
            let key = try PrivateKey(dataRepresentation: handle, authenticationContext: SecureEnclaveSigner.shared)
        }
        """)
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, shared)]).isEmpty, "a context that is kept and used again")
        let after = code("""
        func signEach(_ texts: [Data]) {
            let key = try PrivateKey(dataRepresentation: handle, authenticationContext: Self.shared)
        }
        static let shared = { let context = LAContext(); return context }()
        """)
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, after)]).isEmpty, "a context made after signEach and handed to the key in it")
        let afterFresh = code("""
        func signEach(_ texts: [Data]) {
            let key = try PrivateKey(dataRepresentation: handle, authenticationContext: other)
        }
        func other() { let context = LAContext() }
        """)
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, afterFresh)]).isEmpty, "a fresh context in another function")
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, good), ("Shared/Other.swift", code("let k = try PrivateKey(authenticationContext: context)"))]).isEmpty, "a second place that hands a context")
        #expect(!Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, code("func signEach(_ texts: [Data]) { }"))]).isEmpty, "no context at all")
        #expect(Self.contextProblems(in: [(Self.platform, Self.platformReader), (Self.signer, code("// let c = LAContext()\n" + good))]).isEmpty, "a comment is not a context")
        let confirming = code("static var device: Biometry { let context = LAContext(); context.evaluatePolicy(.x, localizedReason: r) { _, _ in }; return .none }")
        #expect(!Self.contextProblems(in: [(Self.platform, confirming), (Self.signer, good)]).isEmpty, "the biometry's context confirms something")
        let handing = code("static var device: Biometry { let context = LAContext(); let k = try PrivateKey(authenticationContext: context); return .none }")
        #expect(!Self.contextProblems(in: [(Self.platform, handing), (Self.signer, good)]).isEmpty, "the biometry's context is handed to a key")
        #expect(!Self.contextProblems(in: [(Self.signer, good)]).isEmpty, "the biometry is not asked for by a context of the platform file")
        #expect(Self.signEachBody(in: code("func signEach(_ a: [Data]) { if x { y } }\nfunc z() { let context = LAContext() }")) == " if x { y } ")
    }

    @Test("the scan sees a key whose flags lost the presence, or that is made some other way")
    func keyScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        let good = code("""
        private static func confirmation(of kind: KeyKind) -> SecAccessControlCreateFlags {
            switch kind.confirmation {
            case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet]
            case .presence: [.privateKeyUsage, .userPresence]
            }
        }
        func create() {
            guard let control = SecAccessControlCreateWithFlags(
                nil, accessible(kind), confirmation(of: kind), &error
            ) else { }
        }
        """)
        #expect(Self.accessControlProblems(in: [(Self.signer, good)]).isEmpty)
        #expect(!Self.accessControlProblems(in: [(Self.signer, good.replacingOccurrences(of: ", .userPresence]", with: "]"))]).isEmpty, "the passcode's presence dropped")
        #expect(!Self.accessControlProblems(in: [(Self.signer, good.replacingOccurrences(of: ", .biometryCurrentSet]", with: "]"))]).isEmpty, "the old key's biometric dropped")
        #expect(!Self.accessControlProblems(in: [(Self.signer, good.replacingOccurrences(of: "confirmation(of: kind), &error", with: "[], &error"))]).isEmpty, "a key made with no flags")
        #expect(!Self.accessControlProblems(in: [(Self.signer, good), ("Shared/Other.swift", code("SecAccessControlCreateWithFlags(nil, x, [], &e)"))]).isEmpty, "a second key made")
    }

    @Test("no source of the app gives a context a duration for which an earlier unlock is reused")
    func noReuse() {
        let sources = Self.sources()
        #expect(sources.contains { $0.path.hasSuffix("SecureEnclaveSigner.swift") }, "the scan reads the signer")
        #expect(Self.offenders(in: sources).isEmpty, Comment(rawValue: "a reuse duration: \(Self.offenders(in: sources))"))
    }

    @Test("the scan sees the line, and not a comment about it")
    func scanSees() {
        let line = "context.touchIDAuthentication\(Self.property) = 10"
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code(line))]) == ["a.swift"])
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code("// \(line)"))]).isEmpty)
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code("let context = LAContext()"))]).isEmpty)
    }
}
