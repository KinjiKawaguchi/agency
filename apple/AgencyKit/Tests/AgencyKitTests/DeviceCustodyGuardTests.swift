import Foundation
import Testing

/// The apps' keys are made only in the Secure Enclave, so the app says `hardware` when it asks to be added (agency#853). Which custody the app
/// states is chosen where the pairing is made, in the app target, where no test reaches it; a pairing made with another custody (or a store
/// whose custody is a stand-in) passes every other test, so the source is read here.
@Suite("The app says hardware when it asks to be added")
struct DeviceCustodyGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The source without its comment lines.
    static func code(of text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }.joined(separator: "\n")
    }

    @Test("the pairing store of the app is made with the custody its signer says, and the app names none itself")
    func wired() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        let code = Self.code(of: text)
        #expect(code.contains("PairingStore(client: client, key: $0.publicKey, label: deviceLabel, custody: $0.custody)"))
        #expect(!code.contains("custody: .hardware"), "a literal would claim hardware for whatever signer the session was given")
    }

    private static let enclave = "Shared/Native/SecureEnclaveSigner.swift"

    /// A type that is a signer of the device's key: declared with `DeviceSigner` among what it conforms to, in its own declaration or an extension.
    private static let signerDeclaration = try! NSRegularExpression(pattern: #"\b(?:(?:struct|class|enum|actor|extension)\s+[\w.]+\s*(?:<[^{]*?>)?\s*:[^{]*\bDeviceSigner\b|extension\s+DeviceSigner\b)"#)

    /// The sources of a signer that is not the Secure Enclave's and still says `hardware`, however it spells it: a signer is what claims where its key is kept,
    /// and `hardware` is for the enclave's alone.
    static func hardwareClaims(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { source in
            let range = NSRange(source.code.startIndex..., in: source.code)
            return source.path != enclave && signerDeclaration.firstMatch(in: source.code, range: range) != nil && source.code.contains("hardware")
        }.map(\.path)
    }

    @Test("the Secure Enclave's signer says hardware, and no other signer of the app or the package says it")
    func onlyTheEnclaveSaysHardware() throws {
        let sources = SignatureSheetGuardTests.sources()
        let enclaveCode = try #require(sources.first { $0.path == Self.enclave }?.code)
        #expect(enclaveCode.contains("var custody: Custody { .hardware }"))
        let key = try #require(sources.first { $0.path == "AgencyKit/Sources/AgencyProtocol/DeviceKey.swift" }?.code)
        #expect(key.contains("public var custody: Custody { .file }"), "a key in memory is a file's")
        #expect(Self.hardwareClaims(in: sources).isEmpty, Comment(rawValue: "a signer other than the enclave's says hardware: \(Self.hardwareClaims(in: sources))"))
    }

    @Test("the scan sees a signer elsewhere that says hardware in any spelling, and not the enclave's, a comment, or a type that is no signer")
    func hardwareScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        let claim = "struct Other: DeviceSigner { var custody: Custody { return .hardware } }"
        #expect(Self.hardwareClaims(in: [("Shared/Other.swift", code(claim))]) == ["Shared/Other.swift"])
        #expect(Self.hardwareClaims(in: [("AgencyKit/Sources/X.swift", code("extension Thing: Sendable, DeviceSigner {\n let custody = Custody.hardware\n}"))]) == ["AgencyKit/Sources/X.swift"])
        #expect(Self.hardwareClaims(in: [("Shared/Other.swift", code("final class A: DeviceSigner, @unchecked Sendable { var custody: Custody { Custody(rawValue: \"hardware\")! } }"))]) == ["Shared/Other.swift"])
        #expect(Self.hardwareClaims(in: [("Shared/Generic.swift", code("struct GenericSigner<Inner: Sendable>: DeviceSigner { var custody: Custody { .hardware } }"))]) == ["Shared/Generic.swift"], "a generic signer")
        #expect(Self.hardwareClaims(in: [("Shared/Generic.swift", code("final class Box<A: Sendable & Equatable, B>: DeviceSigner, @unchecked Sendable { let custody = Custody.hardware }"))]) == ["Shared/Generic.swift"], "with several parameters and constraints")
        #expect(Self.hardwareClaims(in: [("Shared/Generic.swift", code("extension Box: DeviceSigner where Inner == Int { var custody: Custody { .hardware } }"))]) == ["Shared/Generic.swift"], "an extension with a where clause")
        #expect(Self.hardwareClaims(in: [("Shared/Default.swift", code("extension DeviceSigner { var custody: Custody { .hardware } }"))]) == ["Shared/Default.swift"], "a default for every signer, in a file that declares none")
        #expect(Self.hardwareClaims(in: [("Shared/Default.swift", code("extension Outer.Inner: DeviceSigner { var custody: Custody { .hardware } }"))]) == ["Shared/Default.swift"], "a qualified name")
        #expect(Self.hardwareClaims(in: [("Shared/Default.swift", code("extension DeviceSignerCache { var kind: Custody { .hardware } }"))]).isEmpty, "a type whose name only begins like the protocol's")
        #expect(Self.hardwareClaims(in: [(Self.enclave, code(claim))]).isEmpty, "the enclave's signer is the one that may")
        #expect(Self.hardwareClaims(in: [("Shared/Other.swift", code("// struct Other: DeviceSigner { return .hardware }"))]).isEmpty)
        #expect(Self.hardwareClaims(in: [("Shared/Other.swift", code("struct Label { var kind: Custody { .hardware } }"))]).isEmpty, "a type that is no signer may name it (the words, the rules)")
    }

    @Test("the only signer the app makes is the Secure Enclave's, so that `hardware` is true")
    func onlyTheEnclave() throws {
        let vault = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/SecureEnclaveVault.swift"), encoding: .utf8)
        let signer = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/SecureEnclaveSigner.swift"), encoding: .utf8)
        #expect(Self.code(of: signer).contains("guard SecureEnclave.isAvailable else { throw SecureEnclaveError.unavailable }"), "a key is made only where the enclave is")
        #expect(!Self.code(of: vault).contains("SoftwareP256Signer"), "the app's vault has no software key to fall back to")
    }

    @Test("the request card says what the device claims of its key beside the pairing code")
    func claimIsShown() throws {
        let card = try String(contentsOf: Self.root().appendingPathComponent("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift"), encoding: .utf8)
        let code = Self.code(of: card)
        let codeLine = try #require(code.range(of: "CodeView(code: request.pairingCode, caption: Ja.Devices.codeOf(request.label))"))
        let claimLine = try #require(code.range(of: "Text(request.custodyClaim)"))
        #expect(claimLine.lowerBound > codeLine.lowerBound, "the claim comes after the code, in the card of a request")
        let compare = try #require(code.range(of: "Text(Ja.Devices.compare)"))
        #expect(claimLine.lowerBound < compare.lowerBound, "and before the sentence that says to compare the codes")
        let viaLine = try #require(code.range(of: "Text(request.viaWords)"))
        #expect(viaLine.lowerBound > claimLine.lowerBound && viaLine.lowerBound < compare.lowerBound, "how it arrived is said with the claim, before the codes are compared")
    }

    @Test("the scan sees a pairing made with a literal custody, and a comment is not one")
    func scanSees() {
        #expect(Self.code(of: "PairingStore(client: client, key: k, label: l, custody: .hardware)").contains("custody: .hardware"))
        #expect(!Self.code(of: "// custody: .hardware").contains("custody: .hardware"))
    }
}
