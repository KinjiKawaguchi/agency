import Foundation
import Testing

/// A P-256 signature of the app is made in one place, `LowSSignature.sign`, which hands it over with a low `s`; its two callers are the software signer of the package
/// and the Secure Enclave's signer of the app target. `LowSSignature.normalized` is not public, so no other module can build a signature without it, and the source is
/// read here, as `SignatureSheetGuardTests` does, for what the compiler cannot hold: no call that makes a signature outside the file of `LowSSignature`, since an app
/// target is not compiled on Linux and a key's own `signature(for:)` is public.
@Suite("A signature is sent with a low s")
struct LowSSignatureGuardTests {
    static let home = "AgencyKit/Sources/AgencyProtocol/LowSSignature.swift"

    /// The ways a source makes a P-256 signature: the key's own call, and the Security framework's.
    static let makers = [".signature(for:", "SecKeyCreateSignature"]

    /// The sources that make a signature other than `LowSSignature` does.
    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { source in source.path != home && makers.contains { source.code.contains($0) } }.map(\.path)
    }

    /// The calls of `code` that make a signature and are not the argument of `normalized(`: the text of the 40 characters before each. The enclave's key cannot
    /// be made where the package is tested, so what its function hands over is read here.
    static func unnormalized(in code: String) -> [String] {
        var found: [String] = []
        var rest = Substring(code)
        while let hit = rest.range(of: ".signature(for:") {
            let before = String(rest[rest.startIndex..<hit.lowerBound].suffix(40))
            if !before.contains("normalized(") { found.append(before) }
            rest = rest[hit.upperBound...]
        }
        return found
    }

    @Test("no source but LowSSignature makes a P-256 signature")
    func onlyLowSSignatureSigns() {
        #expect(Self.offenders(in: SignatureSheetGuardTests.sources()).isEmpty)
    }

    @Test("LowSSignature makes them, for the two keys, and the two signers ask it to")
    func theCallsAreThere() {
        let sources = SignatureSheetGuardTests.sources()
        let home = sources.first { $0.path == Self.home }?.code ?? ""
        #expect(home.components(separatedBy: ".signature(for:").count - 1 == 2, "one call for a software key and one for an enclave key")
        #expect(Self.unnormalized(in: home).isEmpty, "each of them is handed over through `normalized`")
        let asking = sources.filter { $0.path != Self.home && $0.code.contains("LowSSignature.sign(") }.map(\.path).sorted()
        #expect(asking == ["AgencyKit/Sources/AgencyProtocol/DeviceKey.swift", "Shared/Native/SecureEnclaveSigner.swift"])
    }

    @Test("the guard names a source that makes a signature elsewhere, and none that does not")
    func guardWorks() {
        let bare = [("A.swift", "return try key.signature(for: text).rawRepresentation")]
        let wrappedByHand = [("B.swift", "return LowSSignature.normalized(try key.signature(for: text).rawRepresentation)")]
        let security = [("C.swift", "let raw = SecKeyCreateSignature(key, algorithm, data as CFData, &error)")]
        let asking = [("D.swift", "return try LowSSignature.sign(text, with: key)")]
        let own = [(Self.home, "normalized(try key.signature(for: text).rawRepresentation)")]
        #expect(Self.offenders(in: bare) == ["A.swift"])
        #expect(Self.offenders(in: wrappedByHand) == ["B.swift"])
        #expect(Self.offenders(in: security) == ["C.swift"])
        #expect(Self.offenders(in: asking).isEmpty)
        #expect(Self.offenders(in: own).isEmpty)
        #expect(Self.unnormalized(in: "normalized(try key.signature(for: text).rawRepresentation)").isEmpty)
        #expect(Self.unnormalized(in: "return try key.signature(for: text).rawRepresentation").count == 1)
    }
}
