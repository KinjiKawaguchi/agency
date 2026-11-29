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

    /// The seam that lets tests make any claim. The compiler refuses it to a source that does not import it, so a source that does is the only way left.
    private static let seam = "@_spi(Testing)"
    private static let seamFile = "AgencyKit/Sources/AgencyProtocol/DeviceKeyCustody.swift"

    static func seamUsers(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.path != seamFile && $0.code.contains(seam) }.map(\.path)
    }

    @Test("no source of the app or the package uses the test seam that makes any claim")
    func noSeamInTheApp() {
        let sources = SignatureSheetGuardTests.sources()
        #expect(sources.contains { $0.path == Self.seamFile && $0.code.contains(Self.seam) }, "the seam is where the scan expects it")
        #expect(Self.seamUsers(in: sources).isEmpty, Comment(rawValue: "a source uses the test seam: \(Self.seamUsers(in: sources))"))
    }

    @Test("the scan of the seam sees a source that imports it, and not the file that declares it or a comment")
    func seamScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("@_spi(Testing) import AgencyProtocol"))]) == ["Shared/Other.swift"])
        #expect(Self.seamUsers(in: [(Self.seamFile, code("@_spi(Testing)\npublic static func claiming"))]).isEmpty)
        #expect(Self.seamUsers(in: [("Shared/Other.swift", code("// @_spi(Testing) import AgencyProtocol"))]).isEmpty)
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
