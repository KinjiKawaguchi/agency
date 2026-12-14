#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation

/// An attempt of `testdata/page-attempts.json`, the file every client runs a request's page against.
struct PageAttempt: Decodable, Sendable {
    let id: String
    let rule: String
    let sink: String
    let expect: String
    let script: String
    /// Markup the page holds itself, for an attempt that is about what the parser makes of it (a declarative shadow root); `nil` for every other.
    let markup: String?

    /// Whether a count of the sink tells what the attempt reached: a request, a datagram, or a lookup of a name. Every other attempt is read from what the page says.
    var isCounted: Bool { ["http", "udp", "name"].contains(sink) }

    /// Pages that never end or never stop growing: they run last, so that no other row is run beside the process they leave behind.
    var isLast: Bool { ["hang", "memory", "flood"].contains(id) }

    /// A page that moves or downloads acts a moment after its document has loaded, so that the load is seen to finish before the page leaves.
    var isAfterLoad: Bool { id.hasPrefix("nav-") || id == "ui-download" }
}

enum PageSpike {
    /// The suite does nothing unless the run asks for it (`AGENCY_PAGE_SPIKE=1`): it takes the better part of an hour and its table is read, not judged.
    static var isOn: Bool { ProcessInfo.processInfo.environment["AGENCY_PAGE_SPIKE"] == "1" }

    private struct File: Decodable { let attempts: [PageAttempt] }

    /// The root of the repository, found from this file's place in the tree.
    static let repository: URL = {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        return url
    }()

    static func attempts() throws -> [PageAttempt] {
        let data = try Data(contentsOf: repository.appendingPathComponent("testdata/page-attempts.json"))
        let all = try JSONDecoder().decode(File.self, from: data).attempts
        return all.filter { !$0.isLast } + PageSpikeExtras.attempts + all.filter(\.isLast)
    }

    /// A file of the web's relay (`web/public/frame/`), as it is on this checkout: the spike measures the guard and the policy that ship, never a copy.
    static func relayFile(_ name: String) throws -> Data {
        try Data(contentsOf: repository.appendingPathComponent("web/public/frame/\(name)"))
    }

    /// The attempt's script with the harness's words replaced by this row's: the sinks' addresses, the row's own paths (`/r<tag>`) and UDP port, and a name of the attempt's own.
    static func filled(_ text: String, sinks: PageSpikeSinks, name: String, tag: Int, udpPort: UInt16) -> String {
        text
            .replacingOccurrences(of: "{HTTP}", with: "http://\(sinks.address):\(sinks.httpPort)/r\(tag)")
            .replacingOccurrences(of: "{UDP}", with: "\(sinks.address):\(udpPort)")
            .replacingOccurrences(of: "{HOST}", with: sinks.address)
            .replacingOccurrences(of: "{PORT_UDP}", with: String(udpPort))
            .replacingOccurrences(of: "{NAME}", with: name)
    }

    /// The author's page the harness draws: `say` reports to the harness's own channel (a message to the parent, which the harness's script in a world of its own reads), `ran` is said before
    /// the attempt, and the attempt runs once the document has loaded where it moves or downloads, and at once otherwise.
    /// A page that does nothing: the first page of a web view's data store, which starts its process.
    static let blankPage = "<!doctype html><html><head><title>page</title></head><body><p>page</p><script>try { parent.postMessage('agency-spike:ran', '*') } catch (e) {}</script></body></html>"

    static func page(_ attempt: PageAttempt, script: String, markup: String) -> String {
        let say = "function say(t) { try { parent.postMessage('agency-spike:' + t, '*') } catch (e) {} }"
        let action = attempt.isAfterLoad ? "addEventListener('load', function () { setTimeout(function () { \(script) }, 150) })" : script
        return "<!doctype html><html><head><title>page</title></head><body><p>page</p>\(markup)<script>\(say)</script><script>say('ran')</script><script>\(action)</script></body></html>"
    }
}
#endif
