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

    @Test("the pairing store of the app is made with the hardware custody")
    func wired() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        #expect(Self.code(of: text).contains("PairingStore(client: client, key: $0.publicKey, label: deviceLabel, custody: .hardware)"))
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

    @Test("the scan sees a pairing made with another custody, and a comment is not one")
    func scanSees() {
        #expect(!Self.code(of: "PairingStore(client: client, key: k, label: l, custody: .file)").contains("custody: .hardware"))
        #expect(!Self.code(of: "// custody: .hardware").contains("custody: .hardware"))
    }
}
