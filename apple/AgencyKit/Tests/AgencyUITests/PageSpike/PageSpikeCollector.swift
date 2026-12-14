#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import WebKit

/// The rows of a run, as they are made: each gets a tag of its own (its paths at the http sink, its UDP port), so that what reaches a sink after the row is over is still the row's.
@MainActor
final class PageSpikeCollector {
    let attempts: [PageAttempt]
    let loopback: PageSpikeSinks
    let rules: WKContentRuleList
    private(set) var rows: [PageSpikeRow] = []
    private var nextTag = 0
    private var isAfterTermination = false

    init(attempts: [PageAttempt], loopback: PageSpikeSinks, rules: WKContentRuleList) {
        self.attempts = attempts
        self.loopback = loopback
        self.rules = rules
    }

    /// The attempts a configuration is run with at a place: all of them on the loopback address; on the machine's own, the ones with a sink that counts requests or datagrams (a name is
    /// the resolver's, whatever the address); and in the mutant, only those that the page's origin or the guard decides.
    func attempts(in configuration: PageSpikeConfiguration, place: String) -> [PageAttempt] {
        switch (configuration, place) {
        case (.originMutant, _): attempts.filter { PageSpikeConfiguration.isOriginSensitive($0.id) }
        case (_, "loopback"): attempts
        default: attempts.filter { $0.isCounted && $0.sink != "name" }
        }
    }

    /// The first page of a store starts its web content process, which on a cold machine takes longer than any row may: it is run first and not kept.
    func warmUp(_ configuration: PageSpikeConfiguration, store: WKWebsiteDataStore) async {
        guard let udp = try? await loopback.makeRowUdp() else { return }
        _ = await PageSpikeView.run(PageSpikeView.Plan(page: PageSpike.blankPage, kind: configuration, store: store, sinks: loopback, proxySinks: loopback, rules: rules, rowUdp: udp))
    }

    func measure(_ attempt: PageAttempt, place: String, sinks: PageSpikeSinks, configuration: PageSpikeConfiguration, index: Int, store: WKWebsiteDataStore) async {
        guard let udp = try? await sinks.makeRowUdp() else { return }
        let tag = nextTag
        nextTag += 1
        let name = "\(place)-c\(index)-\(attempt.id).probe.example"
        let script = PageSpike.filled(attempt.script, sinks: sinks, name: name, tag: tag, udpPort: udp.port)
        let markup = PageSpike.filled(attempt.markup ?? "", sinks: sinks, name: name, tag: tag, udpPort: udp.port)
        var plan = PageSpikeView.Plan(page: PageSpike.page(attempt, script: script, markup: markup), kind: configuration, store: store, sinks: sinks, proxySinks: loopback, rules: rules, rowUdp: udp)
        if attempt.id.hasPrefix("perm-") { plan.settle = .seconds(3) }
        if attempt.isLast { plan.watchSeconds = 8 }
        let outcome = await PageSpikeView.run(plan)
        rows.append(PageSpikeRow(attempt: attempt, place: place, configuration: configuration, name: name, tag: tag, sinks: sinks, udp: udp, outcome: outcome, isAfterTermination: isAfterTermination))
        isAfterTermination = outcome.isTerminated || !outcome.answered
    }

    /// A-scheme-paths: in the configurations that draw the relay, the relay's document asks its scheme for paths it must not be given, and the row says what each was answered.
    func addSchemePaths(_ configuration: PageSpikeConfiguration, store: WKWebsiteDataStore) async {
        guard configuration.isRelay, let udp = try? await loopback.makeRowUdp() else { return }
        let text = await PageSpikeView.schemePaths(kind: configuration, store: store, rules: rules)
        var outcome = PageSpikeOutcome()
        outcome.says = ["ran", text]
        outcome.saysLength = text.count
        outcome.answered = true
        let attempt = PageAttempt(id: "a-scheme-paths", rule: "A-scheme-paths", sink: "none", expect: "report", script: "", markup: nil)
        rows.append(PageSpikeRow(attempt: attempt, place: "loopback", configuration: configuration, name: "", tag: -1, sinks: loopback, udp: udp, outcome: outcome, isAfterTermination: false))
    }
}
#endif
