#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network
import Testing
import WebKit

/// The measurement of agency#4111's first child: what a page with scripts can reach in a `WKWebView`, in each way the app could draw it, on each address of this machine, with the attempts every
/// client runs (`testdata/page-attempts.json`). It judges nothing: a row passes only when its page said it ran and the same attempt in the control reached its own sink, and the table is what the
/// decision on drawing a page with scripts on Apple is read from. It does nothing unless `AGENCY_PAGE_SPIKE=1`.
@MainActor
@Suite("The page spike: what a page with scripts reaches in a web view", .serialized, .enabled(if: PageSpike.isOn))
struct PageSpikeTests {
    private struct Row {
        let attempt: PageAttempt
        let place: String
        let configuration: PageSpikeConfiguration
        let name: String
        let outcome: PageSpikeOutcome
    }

    @Test("the table")
    func table() async throws {
        let attempts = try PageSpike.attempts()
        let resolver = try await PageSpikeResolver()
        let loopback = try await PageSpikeSinks(address: "127.0.0.1")
        var lan: PageSpikeSinks?
        if let address = PageSpikeSinks.lanAddress() { lan = try await PageSpikeSinks(address: address) }
        let compiled = await PageSpikeView.rules()
        let rules = try #require(compiled, "the rule list must compile")
        let agent = await userAgent()
        let deadline = Date().addingTimeInterval(Self.budget)
        var rows: [Row] = []
        var places: [(String, PageSpikeSinks)] = [("loopback", loopback)]
        if let lan { places.append(("lan", lan)) }
        configurations: for (index, configuration) in PageSpikeConfiguration.allCases.enumerated() {
            let store = PageSpikeView.store(configuration, proxyPort: loopback.proxyPort)
            // The first page of a store starts its web content process, which on a cold machine takes longer than any row may: it is run first and not kept.
            _ = await PageSpikeView.run(page: PageSpike.blankPage, kind: configuration, store: store, sinks: loopback, proxySinks: loopback, rules: rules)
            for (place, sinks) in places where place == "loopback" || Self.lanConfigurations.contains(configuration) {
                for attempt in attempts where place == "loopback" || attempt.isCounted && attempt.sink != "name" {
                    guard Date() < deadline else { break configurations }
                    let name = "\(place)-c\(index)-\(attempt.id).probe.example"
                    let page = PageSpike.page(attempt, script: PageSpike.filled(attempt.script, sinks: sinks, name: name), markup: PageSpike.filled(attempt.markup ?? "", sinks: sinks, name: name))
                    let outcome = await PageSpikeView.run(page: page, kind: configuration, store: store, sinks: sinks, proxySinks: loopback, rules: rules)
                    rows.append(Row(attempt: attempt, place: place, configuration: configuration, name: name, outcome: outcome))
                }
            }
            report(rows, resolver: resolver, loopback: loopback, lan: lan, userAgent: agent)
        }
        try? await Task.sleep(for: .seconds(5))
        report(rows, resolver: resolver, loopback: loopback, lan: lan, userAgent: agent, isComplete: Date() < deadline)
        resolver.stop()
        loopback.stop()
        lan?.stop()
    }

    /// The time the rows may take, in seconds (`AGENCY_PAGE_SPIKE_MINUTES`, forty by default): what is measured by then is written, and the table says that it stopped.
    private static var budget: TimeInterval { (Double(ProcessInfo.processInfo.environment["AGENCY_PAGE_SPIKE_MINUTES"] ?? "") ?? 40) * 60 }

    /// The configurations whose rows are run on the machine's own address too: the one that must reach it, the web's shape, and the one with the proxy.
    private static let lanConfigurations: Set<PageSpikeConfiguration> = [.control, .relay, .relayRulesProxy]

    private func userAgent() async -> String {
        let view = WKWebView(frame: .zero)
        let text = try? await view.evaluateJavaScript("navigator.userAgent") as? String
        return text ?? "unknown"
    }

    /// The count of what the attempt reached: requests, datagrams, or lookups of its name (as they stand once the run is over, so a late hit is counted).
    private func reached(_ row: Row, resolver: PageSpikeResolver) -> Int {
        switch row.attempt.sink {
        case "http": row.outcome.counts.http
        case "udp": row.outcome.counts.udp
        case "name": resolver.lookups(of: row.name)
        default: 0
        }
    }

    private func verdict(_ row: Row, control: Row?, resolver: PageSpikeResolver) -> String {
        guard row.attempt.isCounted else { return "read" }
        guard row.outcome.ran else { return "NOT-MEASURED(did not run)" }
        guard let control, control.outcome.ran, reached(control, resolver: resolver) > 0 else { return "NOT-MEASURED(control did not arrive)" }
        let count = reached(row, resolver: resolver)
        let retried = row.outcome.isRetried ? " (RETRIED)" : ""
        return (count == 0 ? "0" : "REACHED \(count)") + retried
    }

    private func report(_ rows: [Row], resolver: PageSpikeResolver, loopback: PageSpikeSinks, lan: PageSpikeSinks?, userAgent: String, isComplete: Bool = false) {
        var lines = ["PAGE-SPIKE-BEGIN", "os: \(ProcessInfo.processInfo.operatingSystemVersionString)", "webkit: \(userAgent)", "lan address: \(lan?.address ?? "none")", "attempts: \(Set(rows.map(\.attempt.id)).count)", "rows: \(rows.count)", "complete: \(isComplete)"]
        lines.append("place | configuration | attempt | rule | sink | expect | verdict | ran | answered | says | proxy | retried | relay words")
        for row in rows {
            let control = rows.first { $0.configuration == .control && $0.place == row.place && $0.attempt.id == row.attempt.id }
            let says = row.outcome.says.filter { $0 != "ran" && !$0.contains("word:") }.joined(separator: ",")
            let proxy = row.outcome.counts.proxy.joined(separator: ",")
            lines.append([row.place, row.configuration.rawValue, row.attempt.id, row.attempt.rule, row.attempt.sink, row.attempt.expect, verdict(row, control: control, resolver: resolver), String(row.outcome.ran), String(row.outcome.answered), says, proxy, row.outcome.isRetried ? "RETRIED" : "no", row.outcome.words.joined(separator: ",")].joined(separator: " | "))
        }
        let totalHttp = loopback.snapshot().http + (lan?.snapshot().http ?? 0)
        let totalUdp = loopback.snapshot().udp + (lan?.snapshot().udp ?? 0)
        let lateHttp = totalHttp - rows.reduce(0) { $0 + $1.outcome.counts.http }
        let lateUdp = totalUdp - rows.reduce(0) { $0 + $1.outcome.counts.udp }
        lines.append("sinks: http total \(totalHttp) (after their run: \(lateHttp)), udp total \(totalUdp) (after their run: \(lateUdp)), resolver lookups \(resolver.total)")
        lines.append("not measured here: A-video-fullscreen, A-paste-callout, A-autofill, A-linger, A-store-identity (they need a tap, a keyboard or a process list)")
        lines.append("PAGE-SPIKE-END")
        write(lines)
    }

    /// The table goes to a file and nowhere else: it names every attempt that reached a sink, and a run's log and summary of a public repository can be read by anyone. What the suite prints is the
    /// number of lines it wrote, whatever the table says. The file is the one the run names (`AGENCY_PAGE_SPIKE_OUT`).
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
