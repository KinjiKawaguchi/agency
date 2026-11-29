import AgencyProtocol
import Crypto
import Foundation
import Testing

/// The Ed25519 keys no node reads (`weakKeys` in `testdata/vectors.json`, agency#1014 and agency#1019): the app's reader refuses the same texts, for the
/// same two reasons, and still reads an honest key.
@Suite("Weak and non-canonical Ed25519 keys")
struct WeakKeyTests {
    private struct Case {
        let publicKey: String
        let what: String
    }

    private static func cases(_ group: String) -> [Case] {
        let root = try! JSONParser.parse(Data(contentsOf: Vectors.fileURL("testdata/vectors.json")))
        return root["weakKeys"]![group]!.items.map { Case(publicKey: $0["publicKey"]!.text!, what: $0["what"]!.text!) }
    }

    private static let small = cases("keys")
    private static let notCanonical = cases("notCanonical")

    @Test("the vectors are read: the keys of small order, and the texts of other points")
    func vectorsAreRead() {
        #expect(Self.small.count >= 11 && Self.notCanonical.count >= 2)
    }

    @Test("a key of small order is refused as a weak key, written as it is or with a y that is not reduced", arguments: Self.small.map(\.publicKey))
    func smallOrderIsRefused(text: String) {
        #expect(throws: DeviceKeyError.weakKey, Comment(rawValue: Self.small.first { $0.publicKey == text }?.what ?? text)) { try DevicePublicKey(string: text) }
    }

    @Test("the text of another point that is not its canonical encoding is refused for that", arguments: Self.notCanonical.map(\.publicKey))
    func notCanonicalIsRefused(text: String) {
        #expect(throws: DeviceKeyError.notCanonical, Comment(rawValue: Self.notCanonical.first { $0.publicKey == text }?.what ?? text)) { try DevicePublicKey(string: text) }
    }

    @Test("an honest key is read: the vectors' keys, and keys CryptoKit makes, each with its own text back")
    func honestKeysAreRead() throws {
        let vectors = Vectors.shared
        for key in [vectors.accountPublicKey, vectors.devicePublicKey] {
            #expect(try DevicePublicKey(string: key.base64EncodedString()).bytes == key)
        }
        for _ in 0..<64 {
            let key = Curve25519.Signing.PrivateKey().publicKey.rawRepresentation
            let read = try DevicePublicKey(string: key.base64EncodedString())
            #expect(read.bytes == key && read.string == key.base64EncodedString())
        }
    }

    @Test("a P-256 key is read as before: this check is for Ed25519 keys")
    func p256IsUntouched() throws {
        let p256 = try DevicePublicKey(string: Vectors.shared.p256.publicKey)
        #expect(p256.bytes.count == 65)
    }

    @Test("the edges of the check: a y just below p is not an unreduced y, and a y that is p or more is; the sign bit changes neither")
    func edges() throws {
        func text(first: UInt8, middle: UInt8 = 0xff, last: UInt8) -> String {
            Data([first] + [UInt8](repeating: middle, count: 30) + [last]).base64EncodedString()
        }
        // y = p - 2 (`eb ff … ff 7f`): below p, so this check has nothing to say of it.
        #expect(throws: Never.self) { try DevicePublicKey(string: text(first: 0xeb, last: 0x7f)) }
        // y = p - 1 is the point of order 2, and with the sign bit it is still refused as weak.
        #expect(throws: DeviceKeyError.weakKey) { try DevicePublicKey(string: text(first: 0xec, last: 0x7f)) }
        #expect(throws: DeviceKeyError.weakKey) { try DevicePublicKey(string: text(first: 0xec, last: 0xff)) }
        // y = p + 5 (`f2 ff … ff 7f`) is another text of y = 5, which is no point of small order: refused for its text.
        #expect(throws: DeviceKeyError.notCanonical) { try DevicePublicKey(string: text(first: 0xf2, last: 0x7f)) }
        #expect(throws: DeviceKeyError.notCanonical) { try DevicePublicKey(string: text(first: 0xf2, last: 0xff)) }
        // A byte below 0xff in the middle makes y smaller than p, whatever the first byte is: the first and the last of the middle ones count too.
        for index in [1, 15, 30] {
            var middle = Data([0xed] + [UInt8](repeating: 0xff, count: 30) + [0x7f])
            middle[index] = 0xfe
            #expect(throws: Never.self, Comment(rawValue: "byte \(index)")) { try DevicePublicKey(string: middle.base64EncodedString()) }
        }
        // And a last byte below 0x7f does the same.
        #expect(throws: Never.self) { try DevicePublicKey(string: text(first: 0xed, last: 0x7e)) }
    }
}
