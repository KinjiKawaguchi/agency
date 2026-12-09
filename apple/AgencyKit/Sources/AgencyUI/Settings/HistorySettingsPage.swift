#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI

/// The screen of the row 組織の変更履歴: each version of the orgs the viewer holds the root of that the node keeps, newest first, with when it was signed and what it changed.
public struct HistorySettingsPage: View {
    private let store: OrgHistoryStore?

    public init(store: OrgHistoryStore?) { self.store = store }

    public var body: some View {
        SettingsPage {
            SettingsHead(.history)
            if let store {
                OrgHistoryContent(readings: store.readings, onTryAgain: { Task { await store.refresh() } })
            }
        }
    }
}

/// The page's content, without the store: one part for each org, under its name when there is more than one.
struct OrgHistoryContent: View {
    let readings: [OrgHistoryReading]
    var onTryAgain: (() -> Void)?

    var body: some View {
        ForEach(Array(readings.enumerated()), id: \.offset) { _, reading in
            VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
                if readings.count > 1, let label = reading.whole?.orgLabel { Text(label).font(.headline).wrapping() }
                part(of: reading)
            }
        }
    }

    @ViewBuilder
    private func part(of reading: OrgHistoryReading) -> some View {
        switch reading {
        case .loading, .partial:
            SkeletonCard().accessibilityLabel(Ja.Loading.loading)
        case .unreadable(let failures):
            if let failure = failures.first {
                if failure.why == OrgHistoryStore.noReason {
                    Text(Ja.Settings.History.unreadable).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                } else {
                    FailedRegion(what: Ja.Settings.title(of: .history), why: failure.why, onTryAgain: onTryAgain)
                }
            }
        case .complete(let history, _):
            VersionList(entries: history.entries.reversed())
        }
    }
}

private struct VersionList: View {
    let entries: [HistoryEntry]

    var body: some View {
        SettingsBlock {
            if entries.isEmpty {
                SettingsLine { Text(Ja.Settings.History.empty).foregroundStyle(.secondary).wrapping() }
            } else {
                ForEach(entries) { entry in
                    SettingsLine { VersionLine(entry: entry) }
                }
            }
        }
    }
}

/// One version: its number and when it was signed, then what it changed, one change to a line. What the node did not keep, a signature that is not right and a fork are said
/// under it, in the words the web uses; a valid signature says whose key signed it, as the node gave the line, and nothing else.
private struct VersionLine: View {
    let entry: HistoryEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(Ja.Settings.History.version(entry.version)).font(.body.weight(.semibold))
                if let time = signedAt { Text(time).font(.subheadline).foregroundStyle(.secondary) }
            }
            if entry.isKept { kept } else { note(Ja.Settings.History.notKept) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private var kept: some View {
        if let signature = entry.signature.flatMap(Ja.Settings.History.signature) { note(signature, isWarning: true) }
        if let signer = entry.validSigner { note(Ja.Settings.History.signedBy(signer)) }
        if entry.follows == false { note(Ja.Settings.History.fork, isWarning: true) }
        if let compared = entry.comparedWith { note(Ja.Settings.History.comparedWith(compared)) }
        if entry.changes.isEmpty {
            note(Ja.Settings.History.noChanges)
        } else {
            ForEach(Array(entry.changes.enumerated()), id: \.offset) { _, change in Text(change).wrapping() }
        }
    }

    private func note(_ text: String, isWarning: Bool = false) -> some View {
        Text(text).font(.subheadline).foregroundStyle(isWarning ? Theme.danger : Color.secondary).wrapping()
    }

    private var signedAt: String? {
        entry.at.flatMap(Timestamp.date(from:)).map { JaFormat.slashDateTime($0) }
    }
}
#endif
