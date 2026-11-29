import Foundation
import Testing

/// The apps' keys are made only in the Secure Enclave, so the app says `hardware` when it asks to be added (agency#853). `hardware` can be made only from a
/// key of the Secure Enclave (`DeviceKeyCustody.hardware(of:)`, agency#1040), which the compiler holds to: no other signer and no literal can claim it. What
/// is left is in the app target, where no test reaches it, so the source is read here: that the pairing is made with the signer's claim, that the claim is
/// of the key that signs, and that the test seam that makes any claim is not in the app.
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

    @Test("the pairing store of the app is made with the claim its signer says, with the key the signer signs with")
    func wired() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        let code = Self.code(of: text)
        #expect(code.contains("PairingStore(client: client, key: $0.publicKey, label: deviceLabel, custody: $0.custody)"))
    }

    private static let enclave = "Shared/Native/SecureEnclaveSigner.swift"

    /// What the compiler does not guarantee about the enclave's claim: that it is made from the key the signer signs with. A signer that holds an enclave key
    /// and signs with another would still say `hardware`, and a claim is of one key (`covers`), so the public key and the claim have to come from the same one.
    private static let enclaveInit = "init(handle: Data) throws { let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle) self.handle = handle publicKey = try DevicePublicKey(p256X963: key.publicKey.x963Representation) custody = .hardware(of: key) }"

    @Test("the Secure Enclave's signer makes its claim and its public key from the same key, and makes the claim once")
    func claimIsOfTheSigningKey() throws {
        let sources = SignatureSheetGuardTests.sources()
        let enclaveCode = try #require(sources.first { $0.path == Self.enclave }?.code)
        #expect(enclaveCode.contains(Self.enclaveInit))
        #expect(enclaveCode.components(separatedBy: ".hardware(of:").count == 2, "one claim, made in the initializer")
    }

    /// The seam that lets tests make any claim. Across modules the compiler refuses it to a source that does not write the import; inside `AgencyProtocol` an SPI
    /// declaration is visible without one, so the call is looked for as well as the import, and the import by `_spi` alone, whatever is written around it
    /// (spaces inside the parentheses, another name), and the call by the bare word `claiming`, whatever is written around it (a space before the parenthesis,
    /// a reference to the function): the declaration is the only place the word is written in the sources. The seam always names a key, so even a call could not make a claim of
    /// `hardware` that covers every key; none is made outside the file that declares it.
    private static let seams = ["_spi", "claiming"]
    private static let seamFile = "AgencyKit/Sources/AgencyProtocol/DeviceKeyCustody.swift"

    static func seamUsers(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { source in source.path != seamFile && seams.contains { source.code.contains($0) } }.map(\.path)
    }

    /// Sources that read what is internal to a module: an app is built without it, and a test of the app's code reaches only what the app shows.
    static func testableUsers(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.code.contains("@testable import") }.map(\.path)
    }

    @Test("no source of the app or the package uses the test seam that makes any claim, by its import or by a call")
    func noSeamInTheApp() {
        let sources = SignatureSheetGuardTests.sources()
        #expect(sources.contains { $0.path == Self.seamFile && $0.code.contains("@_spi(Testing)") && $0.code.contains("claiming(") }, "the seam is where the scan expects it")
        #expect(Self.seamUsers(in: sources).isEmpty, Comment(rawValue: "a source uses the test seam: \(Self.seamUsers(in: sources))"))
    }

    @Test("no source of the app or the package imports a module with `@testable`")
    func noTestableInTheApp() {
        let sources = SignatureSheetGuardTests.sources()
        #expect(sources.count > 50, "the scan reads the sources")
        #expect(Self.testableUsers(in: sources).isEmpty, Comment(rawValue: "a source imports with @testable: \(Self.testableUsers(in: sources))"))
    }

    @Test("the scans see a source that imports the seam, or calls it from inside the package, or imports with @testable, and not a comment or the declaring file")
    func scansSee() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("@_spi(Testing) import AgencyProtocol"))]) == ["Shared/Other.swift"])
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("@_spi( Testing ) import AgencyProtocol"))]) == ["Shared/Other.swift"], "spaces inside the parentheses")
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("@_spi (Other) import AgencyProtocol"))]) == ["Shared/Other.swift"], "another name, a space before the parenthesis")
        let inside = "AgencyKit/Sources/AgencyProtocol/Other.swift"
        #expect(Self.seamUsers(in: [(inside, code("struct S: DeviceSigner { var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) } }"))]) == [inside], "a call from inside the module needs no import")
        #expect(Self.seamUsers(in: [(inside, code("extension DeviceKeyCustody { static var any: Self { claiming(.hardware, of: key) } }"))]) == [inside], "a call without the dot")
        #expect(Self.seamUsers(in: [(inside, code("let made = DeviceKeyCustody.claiming (.hardware, of: key)"))]) == [inside], "a space before the parenthesis")
        #expect(Self.seamUsers(in: [(inside, code("let make = DeviceKeyCustody.claiming\nlet claim = make(.hardware, key)"))]) == [inside], "a reference to the function, called later")
        #expect(Self.seamUsers(in: [(Self.seamFile, code("@_spi(Testing)\npublic static func claiming(_ word: Custody, of key: DevicePublicKey)"))]).isEmpty)
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("// @_spi(Testing) import AgencyProtocol\n// .claiming(.hardware, of: key)"))]).isEmpty)
        #expect(Self.seamUsers(in: [(Self.seamFile, code("@_spi( Testing )\npublic static func claiming(_ word: Custody, of key: DevicePublicKey)"))]).isEmpty, "the declaring file may write it any way")
        #expect(Self.testableUsers(in: [("Shared/Other.swift", code("@testable import AgencyModel"))]) == ["Shared/Other.swift"])
        #expect(Self.testableUsers(in: [("Shared/Other.swift", code("// @testable import AgencyModel\nimport AgencyModel"))]).isEmpty)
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
}
