import Foundation
import Testing
@_spi(Testing) import AgencyProtocol

@Suite("What a signer says of where its key is kept")
struct DeviceKeyCustodyTests {
    private let software = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    private let another = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32))

    /// A signer of one key that claims another key's custody, as a signer built on the enclave's key would if it signed with something else.
    private struct Borrowing: DeviceSigner {
        let inner: SoftwareP256Signer
        let claim: DeviceKeyCustody
        var publicKey: DevicePublicKey { inner.publicKey }
        var custody: DeviceKeyCustody { claim }
        func sign(_ text: Data, reason: String) async throws -> Data { try await inner.sign(text, reason: reason) }
    }

    @Test("a key in memory says it is a file's: it never claims hardware, and the claim is its own")
    func softwareSaysFile() {
        #expect(software.custody == .file && software.custody.word == .file)
        #expect(software.ownCustody == .file)
    }

    @Test("a claim of no key in particular (a file's, a browser's) is of any key")
    func unboundClaims() {
        for claim in [DeviceKeyCustody.file, .browser] {
            #expect(claim.covers(software.publicKey) && claim.covers(another.publicKey))
        }
        #expect(DeviceKeyCustody.browser.word == .browser)
    }

    @Test("a claim made from a key is of that key alone: a signer that signs with another key states nothing")
    func boundClaims() {
        let claim = DeviceKeyCustody.claiming(.hardware, of: software.publicKey)
        #expect(claim.covers(software.publicKey) && !claim.covers(another.publicKey))
        #expect(Borrowing(inner: software, claim: claim).ownCustody == claim, "its own key's claim is stated")
        #expect(Borrowing(inner: another, claim: claim).ownCustody == nil, "the claim of another key is not")
    }

    @Test("two claims are the same only when the word and the key are")
    func equality() {
        #expect(DeviceKeyCustody.claiming(.hardware, of: software.publicKey) != .claiming(.hardware, of: another.publicKey))
        #expect(DeviceKeyCustody.claiming(.file, of: software.publicKey) != .file, "a claim of a key is not a claim of none")
        #expect(DeviceKeyCustody.claiming(.hardware, of: software.publicKey) == .claiming(.hardware, of: software.publicKey))
    }
}
