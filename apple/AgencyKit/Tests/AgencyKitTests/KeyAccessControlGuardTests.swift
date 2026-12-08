import Foundation
import Testing

/// What a device key asks of the person, and what destroys it, is fixed when the key is made and cannot be changed afterwards, so the lines that make it are pinned: a key
/// made now takes Face ID or the passcode (`.userPresence`), a key that takes the passcode is destroyed when the passcode is removed, and `.biometryCurrentSet` is
/// only for a key that was made to take Face ID alone and is still in use. The key does not say who may use it; the custody claim is of where it is kept.
@Suite("The device key's access control")
struct KeyAccessControlGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The code of the source (a comment is not code) with each run of white space as one space, so that a line may be wrapped.
    private static func collapsed(_ relative: String) throws -> String {
        let text = try String(contentsOf: root().appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let signer = "Shared/Native/SecureEnclaveSigner.swift"

    /// Each line that must be in the signer, and what it keeps.
    private static let required: [(code: String, why: String)] = [
        ("switch kind.confirmation { case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet] case .presence: [.privateKeyUsage, .userPresence] }", "the flags follow what the kind asks (`KeyKind.confirmation`, tested in the package)"),
        ("kind.isDestroyedWithPasscode ? kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly : kSecAttrAccessibleWhenUnlockedThisDeviceOnly", "a key that takes the passcode is destroyed when the passcode is removed"),
        ("nil, accessible(kind), confirmation(of: kind), &error", "the key's access control is made with the kind's flags and its accessibility"),
        ("try service.add(key.dataRepresentation, account: kind.account(host: host), accessible: accessible(kind))", "the handle is kept under the kind's account and with the same accessibility"),
        ("static var made: KeyProtection { .platform }", "a key is made as the platform says"),
        ("KeyKind.lookOrder(isMac: false)", "an iPhone looks for the kinds in the package's order"),
        ("for kind in lookedFor { try service.delete(account: kind.account(host: host)) }", "making the key again deletes a key of either kind, so that the old one does not come back"),
        ("if let handle = try service.read(account: kind.account(host: host)) { return (handle, .of(kind, biometry: .device)) }", "a stored key is of the kind of the account it is under, and its words name the device's biometry"),
        ("let kind = protection.kind", "a key is made as the kind of the protection that is made now"),
    ]

    @Test("the lines that fix the key's access control are there")
    func required() throws {
        let text = try Self.collapsed(Self.signer)
        for line in Self.required { #expect(text.contains(line.code), "\(line.code): \(line.why)") }
    }

    @Test("the devices screen says, for a key that takes the passcode, that a lost device is removed at once")
    func lostDeviceIsSaid() throws {
        let text = try Self.collapsed("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift")
        #expect(text.contains("if protection.kind == .passcode { Text(Ja.Devices.ifLost)"))
    }

    @Test("`.biometryCurrentSet` is only the flag of a key made to take Face ID alone")
    func faceIDAloneIsOnlyForTheOldKey() throws {
        let text = try Self.collapsed(Self.signer)
        #expect(Self.count(of: ".biometryCurrentSet", in: text) == 1)
        #expect(text.contains("case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet]"))
    }

    @Test("an iPhone or iPad makes a key that takes the passcode")
    func platformMakesPasscode() throws {
        let text = try Self.collapsed("Shared/Native/KeyProtection+Platform.swift")
        #expect(text.contains("#else .of(.passcode, biometry: .device) #endif"))
    }

    /// The one confirmation that signs several texts (`signEach`) is for one change of the person's devices across their orgs, and its sheet says how many. The first two
    /// call it with the texts of every org; the signer's own `sign` forwards its one text, which is one text and one confirmation. A fourth caller (a batch of decisions, say)
    /// would have one passcode sign many decisions without the count shown. A call is counted whatever its receiver is: `signer.signEach(`, or a bare `signEach(` in an extension.
    private static let signEachCallers = [
        "AgencyKit/Sources/AgencyModel/Devices/DeviceChangeSender+Rename.swift",
        "AgencyKit/Sources/AgencyModel/Devices/DeviceChangeSender.swift",
        "Shared/Native/SecureEnclaveSigner.swift",
    ]

    /// The source directories of every target of the app, as `project.yml` lists them under each target's `sources`, and the package's own sources: a caller added to any of
    /// them is seen. A directory that is not listed there is not the app's code.
    private static func appCode() throws -> [String] {
        let project = try String(contentsOf: root().appendingPathComponent("project.yml"), encoding: .utf8)
        var directories = ["AgencyKit/Sources"]
        var isInSources = false
        for line in project.split(separator: "\n", omittingEmptySubsequences: false) {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed == "sources:" { isInSources = true; continue }
            guard isInSources, trimmed.hasPrefix("- ") else { isInSources = false; continue }
            directories.append(String(trimmed.dropFirst(2)))
        }
        return Array(Set(directories)).sorted()
    }

    /// The paths (relative to the apple directory) of the sources of the app that call `signEach`, once for each call (a declaration is not a call). Muter's copy of the package (`..._mutated`) is not the app.
    private static func signEachCalls() throws -> [String] {
        var calls: [String] = []
        for directory in try appCode() {
            let entries = FileManager.default.enumerator(atPath: root().appendingPathComponent(directory).path)?.compactMap { $0 as? String } ?? []
            for entry in entries where entry.hasSuffix(".swift") && !entry.contains("_mutated/") {
                let relative = directory + "/" + entry
                calls += Array(repeating: relative, count: Self.signEachCallCount(in: try collapsed(relative)))
            }
        }
        return calls.sorted()
    }

    @Test("every target of the app is scanned for the callers of signEach")
    func signEachScansEveryTarget() throws {
        #expect(try Self.appCode() == ["AgencyKit/Sources", "App", "Mac", "NotificationService", "Shared", "Widgets"])
    }

    @Test("one confirmation signs several texts only for the removal of a device and the rename of one, each across the person's orgs, and the signer's own sign forwards one text")
    func signEachHasTwoCallers() throws {
        let calls = try Self.signEachCalls()
        #expect(calls == Self.signEachCallers, Comment(rawValue: "the calls are in \(calls)"))
    }

    /// The calls of `signEach` in code: every mention with its parenthesis, less the declarations.
    private static func signEachCallCount(in code: String) -> Int {
        count(of: "signEach(", in: code) - count(of: "func signEach(", in: code)
    }

    @Test("the scan of the callers of signEach sees a call through a receiver and through implicit self, and not a declaration")
    func signEachScan() {
        #expect(Self.signEachCallCount(in: "let a = try await signer.signEach(texts, reason: r)") == 1)
        #expect(Self.signEachCallCount(in: "extension DeviceSigner { func f() async throws { _ = try await signEach(texts, reason: r) } }") == 1)
        #expect(Self.signEachCallCount(in: "public func signEach(_ texts: [Data], reason: String) async throws -> [Data] { }") == 0)
        #expect(Self.signEachCallCount(in: "func signEach(_ a: [Data]) {} func g() { signEach([]); x.signEach([]) }") == 2)
    }

    @Test("the scan counts a flag once for each time it is written, and sees a wrapped line")
    func scanCounts() {
        #expect(Self.count(of: ".a", in: "x .a y .a") == 2)
        #expect(Self.count(of: ".a", in: "x y") == 0)
    }

    private static func count(of needle: String, in text: String) -> Int {
        text.components(separatedBy: needle).count - 1
    }
}
