import Foundation
import Testing

/// A P-256 signature of the app is made in two places, the software signer of the package and the Secure Enclave's signer of the app target, and each hands it over
/// through `LowSSignature.normalized`. No test on Linux compiles the app target, so the source is read here, as `SignatureSheetGuardTests` does: every call that makes
/// a signature sits inside the normalizing call, and the app has the call it is expected to have.
@Suite("A signature is sent with a low s")
struct LowSSignatureGuardTests {
    private static let call = ".signature(for:"
    private static let wrapper = "LowSSignature.normalized("

    /// The sources whose signature is not wrapped: the call is not within the wrapper's 120 characters before it.
    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { source in
            var rest = Substring(source.code)
            while let hit = rest.range(of: call) {
                let before = rest[rest.startIndex..<hit.lowerBound].suffix(120)
                if !before.contains(wrapper) { return true }
                rest = rest[hit.upperBound...]
            }
            return false
        }.map(\.path)
    }

    @Test("every call that makes a P-256 signature is inside LowSSignature.normalized")
    func everySignatureIsWrapped() {
        #expect(Self.offenders(in: SignatureSheetGuardTests.sources()).isEmpty)
    }

    @Test("the two signers make a signature, so the guard has something to hold to")
    func theCallsAreThere() {
        let sources = SignatureSheetGuardTests.sources()
        let calling = sources.filter { $0.code.contains(Self.call) }.map(\.path).sorted()
        #expect(calling == ["AgencyKit/Sources/AgencyProtocol/DeviceKey.swift", "Shared/Native/SecureEnclaveSigner.swift"])
    }

    @Test("the guard names a call that is not wrapped, and none that is")
    func guardWorks() {
        let bare = [("A.swift", "return try key.signature(for: text).rawRepresentation")]
        let wrapped = [("B.swift", "return LowSSignature.normalized(try key.signature(for: text).rawRepresentation)")]
        let farOff = [("C.swift", "LowSSignature.normalized(x) " + String(repeating: "a ", count: 80) + "key.signature(for: text)")]
        #expect(Self.offenders(in: bare) == ["A.swift"])
        #expect(Self.offenders(in: wrapped).isEmpty)
        #expect(Self.offenders(in: farOff) == ["C.swift"])
    }
}
