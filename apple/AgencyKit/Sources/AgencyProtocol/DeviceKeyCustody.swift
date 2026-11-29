import Foundation
#if canImport(CryptoKit)
import CryptoKit
#endif

/// What a signer says of where its key is kept: the word the device states when it asks to be added (`Custody`), made so that only a key of the Secure
/// Enclave can make `hardware`. A signer cannot claim it without holding one, wherever the code is written, because only CryptoKit makes such a key
/// (`DeviceKeyCustody.hardware(of:)`). `file` and `browser` are made by anyone. Where CryptoKit is absent (swift-crypto on Linux) `hardware` cannot be made.
///
/// A claim made from a key is of that key: `covers(_:)` says whether it is of the key a signer signs with, so that a signer that signs with another key than
/// the enclave's states nothing.
public struct DeviceKeyCustody: Equatable, Sendable {
    /// The word the wire carries.
    public let word: Custody
    /// The key the claim was made from; `nil` for a claim that is of no key in particular.
    private let key: DevicePublicKey?

    private init(word: Custody, key: DevicePublicKey?) {
        self.word = word
        self.key = key
    }

    /// A key in a file or in memory: no more than a file's.
    public static let file = DeviceKeyCustody(word: .file, key: nil)
    /// A non-extractable key of a browser.
    public static let browser = DeviceKeyCustody(word: .browser, key: nil)

    #if canImport(CryptoKit)
    /// A key the Secure Enclave keeps and never gives out. The only way to make `hardware`: it takes the enclave's own key, and the claim is of that key.
    public static func hardware(of key: SecureEnclave.P256.Signing.PrivateKey) -> DeviceKeyCustody {
        DeviceKeyCustody(word: .hardware, key: .p256(key.publicKey.x963Representation))
    }
    #endif

    /// Whether the claim is of `publicKey`: a claim made from a key is of that key alone, and one made from none is of any.
    public func covers(_ publicKey: DevicePublicKey) -> Bool {
        key.map { $0 == publicKey } ?? true
    }

    /// A claim of any word, of a key, for the tests of what is done with a claim (the signers they use say what the app's says). It always names a key, so
    /// that a claim of `hardware` cannot be made that covers every key, even here. `package` access: the app's targets are outside the package, so the
    /// compiler refuses them the call; no source of the package but this file calls it either (`DeviceCustodyGuardTests`), and the tests do.
    package static func claiming(_ word: Custody, of key: DevicePublicKey) -> DeviceKeyCustody {
        DeviceKeyCustody(word: word, key: key)
    }
}

extension DeviceSigner {
    /// What this signer states of where its key is kept: its claim, when the claim is of the key it signs with; nothing otherwise.
    public var ownCustody: DeviceKeyCustody? { custody.covers(publicKey) ? custody : nil }
}
