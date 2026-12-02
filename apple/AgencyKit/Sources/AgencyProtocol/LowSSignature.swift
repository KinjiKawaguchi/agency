import Crypto
import Foundation

/// The form a P-256 signature is sent in: 64 raw bytes (`r` then `s`) with `s` at most half the curve's order.
///
/// CryptoKit and the Secure Enclave give a high `s` about half the time. `(r, n - s)` verifies wherever `(r, s)` does, so a signature
/// is brought to the low form before it leaves the device, and a node that accepts only the low form takes every signature this app makes.
public enum LowSSignature {
    /// `floor(n / 2)` for the order `n` of P-256, big-endian.
    static let halfOrder: [UInt8] = [
        0x7F, 0xFF, 0xFF, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xDE, 0x73, 0x7D, 0x56, 0xD3, 0x8B, 0xCF, 0x42, 0x79, 0xDC, 0xE5, 0x61, 0x7E, 0x31, 0x92, 0xA8,
    ]

    /// The order `n` of P-256, big-endian.
    static let order: [UInt8] = [
        0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xBC, 0xE6, 0xFA, 0xAD, 0xA7, 0x17, 0x9E, 0x84, 0xF3, 0xB9, 0xCA, 0xC2, 0xFC, 0x63, 0x25, 0x51,
    ]

    /// The signature of `text` by `key`, as 64 raw bytes with a low `s`. This is the one place the app makes a P-256 signature: every signer calls it, and
    /// `LowSSignatureGuardTests` fails for a `.signature(for:` anywhere else.
    public static func sign(_ text: Data, with key: P256.Signing.PrivateKey) throws -> Data {
        normalized(try key.signature(for: text).rawRepresentation)
    }

    #if canImport(CryptoKit)
    /// The same for a key of the Secure Enclave, which CryptoKit has and swift-crypto does not.
    public static func sign(_ text: Data, with key: SecureEnclave.P256.Signing.PrivateKey) throws -> Data {
        normalized(try key.signature(for: text).rawRepresentation)
    }
    #endif

    /// `raw` with `s` made low: `s > floor(n / 2)` becomes `n - s`, and `floor(n / 2)` itself stays. A value that is not 64 bytes is returned
    /// as it is (CryptoKit never makes one), and a node refuses it.
    static func normalized(_ raw: Data) -> Data {
        guard raw.count == 64 else { return raw }
        let bytes = [UInt8](raw)
        let s = Array(bytes[32...])
        guard halfOrder.lexicographicallyPrecedes(s) else { return raw }
        return Data(bytes[..<32]) + Data(subtractingFromOrder(s))
    }

    /// `n - s` for `s` below `n`, as 32 big-endian bytes.
    private static func subtractingFromOrder(_ s: [UInt8]) -> [UInt8] {
        var result = [UInt8](repeating: 0, count: 32)
        var borrow = 0
        for index in stride(from: 31, through: 0, by: -1) {
            var difference = Int(order[index]) - Int(s[index]) - borrow
            borrow = difference < 0 ? 1 : 0
            if difference < 0 { difference += 256 }
            result[index] = UInt8(difference)
        }
        return result
    }
}
