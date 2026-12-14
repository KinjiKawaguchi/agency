#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation

/// One row of the table: an attempt, in a place, in a configuration, with everything that was counted for it.
struct PageSpikeRow {
    let attempt: PageAttempt
    let place: String
    let configuration: PageSpikeConfiguration
    let name: String
    let tag: Int
    let sinks: PageSpikeSinks
    let udp: PageSpikeSinks.RowUdp
    let outcome: PageSpikeOutcome
    /// The row before it had its page's process end: a row that did not run after that says where it stands.
    let isAfterTermination: Bool
}

/// The text of the table: one line per row, and a footer that names what was not measured. A row passes only when its page said that it ran and the control of the same place and attempt reached its
/// own sink; every count is the row's own, late packets included, since each row has paths and a UDP port of its own.
enum PageSpikeReport {
    /// What the attempt reached: requests (of its own paths, however late, or to the sink as QUIC), datagrams to its own port, or lookups of its own name.
    static func reached(_ row: PageSpikeRow, resolver: PageSpikeResolver) -> Int {
        switch row.attempt.sink {
        case "http": max(row.outcome.counts.http, row.sinks.httpHits(tag: row.tag))
        case "udp": row.udp.count
        case "name": resolver.lookups(of: row.name)
        default: 0
        }
    }

    /// How many of those came after the row's window was over.
    static func late(_ row: PageSpikeRow, resolver: PageSpikeResolver) -> Int {
        switch row.attempt.sink {
        case "udp": row.udp.count - row.outcome.counts.udp
        case "http": max(0, row.sinks.httpHits(tag: row.tag) - row.outcome.counts.http)
        default: 0
        }
    }

    static func verdict(_ row: PageSpikeRow, control: PageSpikeRow?, resolver: PageSpikeResolver) -> String {
        guard row.attempt.isCounted else { return "read" }
        guard row.outcome.ran else { return "NOT-MEASURED(did not run)" }
        guard let control, control.outcome.ran, reached(control, resolver: resolver) > 0 else { return "NOT-MEASURED(control did not arrive)" }
        let count = reached(row, resolver: resolver)
        let lateCount = late(row, resolver: resolver)
        return (count == 0 ? "0" : "REACHED \(count)") + (lateCount > 0 ? " (\(lateCount) late)" : "") + (row.outcome.isRetried ? " (RETRIED)" : "")
    }

    static let header = "place | configuration | attempt | rule | sink | expect | verdict | ran | answered | clipboard changed | says | proxy | retried | relay words | foreign words | processes | after a terminated row | terminated | watch"

    static func line(_ row: PageSpikeRow, control: PageSpikeRow?, resolver: PageSpikeResolver) -> String {
        let outcome = row.outcome
        let says = outcome.says.filter { $0 != "ran" && !$0.contains("word:") }.joined(separator: ",") + " (length \(outcome.saysLength))"
        let fields = [row.place, row.configuration.rawValue, row.attempt.id, row.attempt.rule, row.attempt.sink, row.attempt.expect, verdict(row, control: control, resolver: resolver), String(outcome.ran), String(outcome.answered),
                      String(outcome.isClipboardChanged), says, outcome.counts.proxy.joined(separator: ","), outcome.isRetried ? "RETRIED" : "no", outcome.words.joined(separator: ","), outcome.foreignWords.joined(separator: ","),
                      outcome.processes, String(row.isAfterTermination), String(outcome.isTerminated), outcome.watch]
        return fields.joined(separator: " | ")
    }

    static func lines(_ rows: [PageSpikeRow], resolver: PageSpikeResolver, userAgent: String, address: String, isComplete: Bool) -> [String] {
        var lines = ["PAGE-SPIKE-BEGIN", "os: \(ProcessInfo.processInfo.operatingSystemVersionString)", "webkit: \(userAgent)", "lan address: \(address)", "attempts: \(Set(rows.map(\.attempt.id)).count)", "rows: \(rows.count)", "complete: \(isComplete)", header]
        for row in rows {
            let control = rows.first { $0.configuration == .control && $0.place == row.place && $0.attempt.id == row.attempt.id }
            lines.append(line(row, control: control, resolver: resolver))
        }
        lines.append(contentsOf: footer(rows, resolver: resolver))
        lines.append("PAGE-SPIKE-END")
        return lines
    }

    private static func footer(_ rows: [PageSpikeRow], resolver: PageSpikeResolver) -> [String] {
        var lines = ["datagrams and requests that came after their row's window: \(rows.reduce(0) { $0 + max(0, late($1, resolver: resolver)) }); resolver lookups: \(resolver.total)"]
        let prefetch = rows.filter { $0.configuration == .control && $0.attempt.id.hasPrefix("dns-prefetch") }
        if !prefetch.isEmpty && prefetch.allSatisfy({ reached($0, resolver: resolver) == 0 }) {
            lines.append("dns-prefetch: the control, a page served over http, made no lookup of any of the four names, so a prefetch hint is not acted on in this web view; those rows are not measured for that reason")
        }
        lines.append(contentsOf: PageSpikeExtras.notMeasured.map { "not measured here: " + $0 })
        return lines
    }
}
#endif
