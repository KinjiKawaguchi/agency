import Foundation

/// The Ed25519 public keys no node reads (`docs/protocol.md`, "Key custody" and the vectors `weakKeys`): a point of small order, written as it is or with a
/// `y` that is not reduced, and the text of any other point that is not its canonical encoding. Both refuse a key that a verifier would take for a good one:
/// a point of small order verifies a signature that was never made with a secret, and a second text for one point would give one key two fingerprints and
/// two device ids.
///
/// CryptoKit has no point arithmetic, so this works on the 32 bytes: a point's `y` is its bytes with the sign bit of the last one left out, and the points of
/// small order are exactly those with one of five values of `y`.
enum Ed25519Points {
    /// The values of `y` (little-endian, sign bit left out) of the eight points of small order, which are the 8-torsion points of the curve: `0` (the two of
    /// order 4), `1` (the identity), `p - 1` (the point of order 2) and `±c` (the four of order 8), with `p = 2^255 - 19`.
    static let smallOrderY: [[UInt8]] = [
        [UInt8](repeating: 0, count: 32),
        [1] + [UInt8](repeating: 0, count: 31),
        [0xec] + [UInt8](repeating: 0xff, count: 30) + [0x7f],
        bytes("c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a"),
        bytes("26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05"),
    ]

    /// Refuses the 32 bytes of an Ed25519 key that a node refuses.
    static func check(_ key: Data) throws {
        guard key.count == 32 else { throw DeviceKeyError.malformedKey }
        var y = [UInt8](key)
        y[31] &= 0x7f
        // `y` is at least `p` (`ed ff … ff 7f` and up): the curve's decoder reduces it, so the text is another way to write the point with `y - p`.
        let isUnreduced = y[31] == 0x7f && y[1...30].allSatisfy { $0 == 0xff } && y[0] >= 0xed
        let reduced = isUnreduced ? [y[0] - 0xed] + [UInt8](repeating: 0, count: 31) : y
        if smallOrderY.contains(reduced) { throw DeviceKeyError.weakKey }
        if isUnreduced { throw DeviceKeyError.notCanonical }
    }

    /// The bytes a hex text writes; a digit that is none is left out, which the length of every constant above is tested against.
    private static func bytes(_ hex: String) -> [UInt8] {
        let digits = Array(hex)
        return stride(from: 0, to: digits.count - 1, by: 2).compactMap { UInt8(String(digits[$0...$0 + 1]), radix: 16) }
    }
}
