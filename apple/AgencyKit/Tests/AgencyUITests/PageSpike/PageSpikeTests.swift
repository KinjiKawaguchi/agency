#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network
import Testing
import WebKit

/// The measurement of agency#4111's first child: what a page with scripts can reach in a `WKWebView`, in each way the app could draw it, on each address of this machine, with the attempts every
/// client runs (`testdata/page-attempts.json`) and the Apple-only ones. It judges nothing: a row passes only when its page said it ran and the same attempt in the control reached its own sink, and
/// the table is what the decision on drawing a page with scripts on Apple is read from. It does nothing unless `AGENCY_PAGE_SPIKE=1`.
@MainActor
@Suite("The page spike: what a page with scripts reaches in a web view", .serialized, .enabled(if: PageSpike.isOn))
struct PageSpikeTests {
    @Test("the table")
    func table() async throws {
        let resolver = try await PageSpikeResolver()
        let loopback = try await PageSpikeSinks(address: "127.0.0.1")
        var lan: PageSpikeSinks?
        if let address = PageSpikeSinks.lanAddress() { lan = try await PageSpikeSinks(address: address) }
        let compiled = await PageSpikeView.rules()
        let rules = try #require(compiled, "the rule list must compile")
        let collector = PageSpikeCollector(attempts: try PageSpike.attempts(), loopback: loopback, rules: rules)
        let agent = await userAgent()
        let deadline = Date().addingTimeInterval(Self.budget)
        configurations: for (index, configuration) in PageSpikeConfiguration.measured.enumerated() {
            let store = PageSpikeView.store(configuration, proxyPort: loopback.proxyPort)
            await collector.warmUp(configuration, store: store)
            for (place, sinks) in Self.places(loopback: loopback, lan: lan, configuration: configuration) {
                for attempt in collector.attempts(in: configuration, place: place) {
                    guard Date() < deadline else { break configurations }
                    await collector.measure(attempt, place: place, sinks: sinks, configuration: configuration, index: index, store: store)
                }
            }
            await collector.addSchemePaths(configuration, store: store)
            write(PageSpikeReport.lines(collector.rows, resolver: resolver, userAgent: agent, address: lan?.address ?? "none", isComplete: false))
        }
        try? await Task.sleep(for: .seconds(5))
        write(PageSpikeReport.lines(collector.rows, resolver: resolver, userAgent: agent, address: lan?.address ?? "none", isComplete: Date() < deadline))
        resolver.stop()
        loopback.stop()
        lan?.stop()
    }

    /// The time the rows may take, in seconds (`AGENCY_PAGE_SPIKE_MINUTES`; by default forty-six on macOS, where a row takes longer, and forty on iOS): what is measured by then is written, and the
    /// table says that it stopped.
    private static var budget: TimeInterval {
        #if os(macOS)
        let defaultMinutes = 46.0
        #else
        let defaultMinutes = 40.0
        #endif
        return (Double(ProcessInfo.processInfo.environment["AGENCY_PAGE_SPIKE_MINUTES"] ?? "") ?? defaultMinutes) * 60
    }

    /// The places a configuration is run at: the loopback address, and the machine's own where the configuration is one of those that are run there.
    private static func places(loopback: PageSpikeSinks, lan: PageSpikeSinks?, configuration: PageSpikeConfiguration) -> [(String, PageSpikeSinks)] {
        var places: [(String, PageSpikeSinks)] = [("loopback", loopback)]
        if let lan, PageSpikeConfiguration.onTheMachinesAddress.contains(configuration) { places.append(("lan", lan)) }
        return places
    }

    private func userAgent() async -> String {
        let view = WKWebView(frame: .zero)
        let text = try? await view.evaluateJavaScript("navigator.userAgent") as? String
        return text ?? "unknown"
    }

    /// The table goes to a file and nowhere else: it names every attempt that reaches a sink, and a run's log of a public repository can be read by anyone signed in to GitHub. What the suite prints is
    /// the number of lines it wrote, whatever the table says. The file is the one the run names (`AGENCY_PAGE_SPIKE_OUT`).
    private func write(_ lines: [String]) {
        let path = ProcessInfo.processInfo.environment["AGENCY_PAGE_SPIKE_OUT"] ?? NSTemporaryDirectory() + "page-spike.txt"
        do {
            try (lines.joined(separator: "\n") + "\n").write(toFile: path, atomically: true, encoding: .utf8)
            print("page spike: table written, \(lines.count) lines")
        } catch {
            print("page spike: table not written")
        }
    }
}
#endif
