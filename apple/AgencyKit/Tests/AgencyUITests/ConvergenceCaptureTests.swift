#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The versions each node holds drawn from a made-up answer (agency#4288), offscreen and never in an app: the newest, a node at it with its teams, a late node in red, one that could not be read,
/// one of an older release, the lines while the node is asked and a failed read; light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG.
@MainActor
@Suite("The versions each node holds, rendered", .serialized)
struct ConvergenceCaptureTests {
    private final class Source: ConvergenceSource, @unchecked Sendable {
        let result: Result<OrgConvergence, Error>
        init(_ result: Result<OrgConvergence, Error>) { self.result = result }
        func about() async throws -> About { About(capabilities: ["convergence"]) }
        func orgConvergence(org: String) async throws -> OrgConvergence { try result.get() }
    }

    private static let now = Date()

    private static func answer() -> OrgConvergence {
        func at(_ minutes: Int) -> String { Timestamp.string(from: now.addingTimeInterval(-Double(minutes) * 60)) }
        let json = #"""
        {"org":"acme","newest":{"version":12,"since":"\#(at(25))"},"nodes":[
         {"node":{"origin":"https://home.example","label":"Home"},"isHome":true,"state":"read","version":12,"tookAt":"\#(at(25))","isLate":false,
          "teams":[{"team":"app","state":"running","applied":12},{"team":"web","state":"running","applied":12}]},
         {"node":{"origin":"https://lab.example","label":"Lab"},"isHome":false,"state":"read","version":11,"tookAt":"\#(at(40))","isLate":true,
          "teams":[{"team":"app","state":"running","applied":11},{"team":"site","state":"notStarted"},{"team":"docs","state":"notConfigured"}]},
         {"node":{"origin":"https://gone.example","label":"Gone"},"isHome":false,"state":"unreachable","reason":"timed out","code":"couldNotReach"},
         {"node":{"origin":"https://old.example","label":"Old"},"isHome":false,"state":"notOffered","release":"0.4.1"}]}
        """#
        return try! JSONDecoder().decode(OrgConvergence.self, from: Data(json.utf8))
    }

    private func store(_ result: Result<OrgConvergence, Error>, reads: Bool = true) async -> ConvergenceStore {
        let store = ConvergenceStore(source: Source(result))
        if reads { await store.refresh(org: "acme") }
        return store
    }

    @Test("the answer, the lines while the node is asked, and a failed read; light and dark, phone and wide")
    func states() async {
        let answered = await store(.success(Self.answer()))
        let failed = await store(.failure(NodeError.http(status: 500, message: "boom")))
        let waiting = await store(.failure(CancellationError()))
        let cases: [(String, ConvergenceStore)] = [("convergence", answered), ("convergence-failed", failed), ("convergence-loading", waiting)]
        for scheme in Snapshot.outputDirectory == nil ? [ColorScheme.light] : [.light, .dark] {
            for width in Snapshot.outputDirectory == nil ? [CGFloat(390)] : [390, 760] {
                for (name, store) in cases {
                    let result = Snapshot.capture(name, ConvergenceSection(store: store, org: "acme", now: { Self.now }), scheme: scheme, width: width)
                    #expect(result.size.height > 40 && !result.png.isEmpty, "\(name) is drawn")
                }
            }
        }
    }

    @Test("an org the node shows nothing for, and one it has not been asked about, draw nothing: no title and no gap")
    func hidden() async {
        let refused = await store(.failure(NodeError.http(status: 403, message: "no")))
        let notAsked = await store(.success(Self.answer()), reads: false)
        for store in [refused, notAsked] {
            let result = Snapshot.render(ConvergenceSection(store: store, org: "acme", now: { Self.now }))
            #expect(result.size.height <= 33, "nothing but the frame's padding")
        }
    }
}
#endif
