@testable import AgencyProtocol
import Foundation
import Testing

/// A signed decision older than the protocol allows is refused by the node, so a device does not send it. The age is the node's own constant, read here from its source, and the
/// boundary is the node's rule applied by this device's clock: whole seconds, over the limit.
@Suite("The age after which a signed decision is not sent")
struct EnvelopeAgeTests {
    private static let made = "2026-11-24T12:00:00Z"
    private let madeAt = Date(timeIntervalSince1970: 1_795_521_600)

    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return url
    }

    @Test("it is the protocol's: the constant of agency-proto the receiving node refuses by, and the 7 days the protocol document names")
    func isTheProtocols() throws {
        let rust = try String(contentsOf: Self.root().appendingPathComponent("crates/agency-proto/src/envelope.rs"), encoding: .utf8)
        let written = try #require(rust.range(of: #"pub const MAX_AGE_SECONDS: i64 = ([0-9* ]+);"#, options: .regularExpression), "the constant is not where it was")
        let product = rust[written].split(separator: "=").last!.dropLast().split(separator: "*").reduce(1) { $0 * (Int($1.trimmingCharacters(in: .whitespaces)) ?? 0) }
        #expect(EnvelopeAge.maxSeconds == product)
        let protocolDocument = try String(contentsOf: Self.root().appendingPathComponent("docs/protocol.md"), encoding: .utf8)
        #expect(protocolDocument.contains("expiry (7 days after it was made"))
        #expect(EnvelopeAge.maxSeconds == 7 * 24 * 3600 && EnvelopeAge.maxSeconds == 604_800)
    }

    @Test("it is passed after a whole second more than the limit, by this device's clock, and not at the limit")
    func boundary() {
        let limit = madeAt.addingTimeInterval(TimeInterval(EnvelopeAge.maxSeconds))
        #expect(!EnvelopeAge.isPast(madeAt: Self.made, now: madeAt))
        #expect(!EnvelopeAge.isPast(madeAt: Self.made, now: limit), "at the limit")
        #expect(!EnvelopeAge.isPast(madeAt: Self.made, now: limit.addingTimeInterval(0.999)), "less than a second over is no second over")
        #expect(EnvelopeAge.isPast(madeAt: Self.made, now: limit.addingTimeInterval(1)), "a whole second over")
        #expect(EnvelopeAge.isPast(madeAt: Self.made, now: limit.addingTimeInterval(30 * 86_400)))
    }

    @Test("a time with a fraction of a second is counted from the instant it names")
    func fraction() {
        let limit = madeAt.addingTimeInterval(TimeInterval(EnvelopeAge.maxSeconds))
        #expect(!EnvelopeAge.isPast(madeAt: "2026-11-24T12:00:00.500Z", now: limit.addingTimeInterval(1.4)))
        #expect(EnvelopeAge.isPast(madeAt: "2026-11-24T12:00:00.500Z", now: limit.addingTimeInterval(1.5)))
    }

    @Test("a time ahead of this device's clock, or one not in the form this app writes, is not old: the node decides")
    func notOld() {
        #expect(!EnvelopeAge.isPast(madeAt: Self.made, now: madeAt.addingTimeInterval(-3_600)))
        let farOn = madeAt.addingTimeInterval(30 * 86_400)
        for unreadable in ["", "yesterday", "2026-02-30T00:00:00Z", "2026-11-24 12:00:00", "2026-11-24T12:00:00+09:00", "2026-11-24T12:00:00", "2026-11-24", "１２６-11-24T12:00:00Z"] {
            #expect(!EnvelopeAge.isPast(madeAt: unreadable, now: farOn), Comment(rawValue: unreadable))
        }
    }
}
