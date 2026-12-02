import Crypto
import Foundation
import Testing

@testable import AgencyProtocol

/// A P-256 signature leaves the device with `s` at most half the order (agency#1420): CryptoKit and the Secure Enclave give a high `s` about half the time, and
/// `(r, n - s)` verifies wherever `(r, s)` does.
@Suite("A P-256 signature is sent with a low s")
struct LowSSignatureTests {
    private static func word(_ last: UInt8) -> Data { Data(repeating: 0, count: 31) + Data([last]) }
    private static let r = Data((0..<32).map { UInt8($0 + 1) })
    private static let half = Data(LowSSignature.halfOrder)
    private static let order = Data(LowSSignature.order)

    private static func raw(s: Data) -> Data { r + s }

    @Test("s = n - 1 comes out as 1, with r as it was")
    func highestBecomesOne() {
        let high = Self.raw(s: Data(LowSSignature.order.dropLast()) + Data([LowSSignature.order[31] - 1]))
        #expect(LowSSignature.normalized(high) == Self.raw(s: Self.word(1)))
    }

    @Test("floor(n / 2) stays, and the next value, floor(n / 2) + 1, becomes floor(n / 2)")
    func theEdge() {
        #expect(LowSSignature.normalized(Self.raw(s: Self.half)) == Self.raw(s: Self.half))
        var above = [UInt8](Self.half)
        above[31] += 1
        #expect(LowSSignature.normalized(Self.raw(s: Data(above))) == Self.raw(s: Self.half))
    }

    @Test("a low s stays: 0, 1, and floor(n / 2) - 1")
    func lowStays() {
        var below = [UInt8](Self.half)
        below[31] -= 1
        for s in [Self.word(0), Self.word(1), Data(below)] {
            #expect(LowSSignature.normalized(Self.raw(s: s)) == Self.raw(s: s))
        }
    }

    @Test("a value that is not 64 bytes is returned as it is")
    func otherLengths() {
        for count in [0, 63, 65, 72] {
            let value = Data(repeating: 0xFF, count: count)
            #expect(LowSSignature.normalized(value) == value)
        }
    }

    private static func isLow(_ raw: Data) -> Bool { !Array(Self.half).lexicographicallyPrecedes([UInt8](raw[32...])) }

    @Test("the signer's signatures all have a low s and verify, though CryptoKit's own are high about half the time")
    func signerSignsLow() async throws {
        let key = P256.Signing.PrivateKey()
        let signer = try SoftwareP256Signer(rawPrivateKey: key.rawRepresentation)
        var rawHigh = 0
        for index in 0..<200 {
            let text = Data("message \(index)".utf8)
            let own = try key.signature(for: text).rawRepresentation
            if !Self.isLow(own) { rawHigh += 1 }
            let sent = try await signer.sign(text, reason: "test")
            #expect(sent.count == 64)
            #expect(Self.isLow(sent))
            #expect(signer.publicKey.verifies(sent, over: text))
        }
        #expect(rawHigh > 0, "the test meets the high form, or it proves nothing")
    }

    @Test("sign(_:with:) makes a signature that is low and verifies, for any key")
    func signMakesLowSignatures() throws {
        let key = P256.Signing.PrivateKey()
        let publicKey = try DevicePublicKey(p256X963: key.publicKey.x963Representation)
        for index in 0..<100 {
            let text = Data("signed \(index)".utf8)
            let sent = try LowSSignature.sign(text, with: key)
            #expect(sent.count == 64)
            #expect(Self.isLow(sent))
            #expect(publicKey.verifies(sent, over: text))
        }
    }

    @Test("the low form of a high signature verifies, and so does the high form it came from")
    func bothFormsVerify() throws {
        let key = P256.Signing.PrivateKey()
        let signer = try SoftwareP256Signer(rawPrivateKey: key.rawRepresentation)
        var checked = 0
        for index in 0..<100 {
            let text = Data("text \(index)".utf8)
            let own = try key.signature(for: text).rawRepresentation
            guard !Self.isLow(own) else { continue }
            let low = LowSSignature.normalized(own)
            #expect(low != own)
            #expect(Self.isLow(low))
            #expect(low.prefix(32) == own.prefix(32))
            #expect(signer.publicKey.verifies(low, over: text))
            #expect(signer.publicKey.verifies(own, over: text))
            checked += 1
        }
        #expect(checked > 0)
    }
}
