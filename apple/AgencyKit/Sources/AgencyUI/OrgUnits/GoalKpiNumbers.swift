#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The head line of a KPI on the goal tab for the owner (`GoalCard.tsx`): a chevron that folds the numbers entered open (the chevron of every list row), the KPI's name, and the button
/// that enters a number. The numbers are business data, so the sheet and the history are covered whenever the iPhone app is not in front.
struct GoalNumbersHead: View {
    let label: String
    let numbers: GoalNumbers
    let org: String
    let store: OutcomesStore
    @State private var isEntering = false

    private var isOpen: Bool { numbers.history != nil }

    var body: some View {
        HStack(spacing: 4) {
            Button(action: toggleHistory) {
                Image(systemName: isOpen ? "chevron.down" : "chevron.right").frame(minWidth: 44, minHeight: 44)
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
            .accessibilityLabel(isOpen ? Ja.Outcomes.History.hide : Ja.Outcomes.History.show)
            .accessibilityAddTraits(isOpen ? .isSelected : [])
            Text(label).font(.subheadline.weight(.semibold)).wrapping().frame(maxWidth: .infinity, alignment: .leading)
            Button { isEntering = true } label: { Image(systemName: "plus").frame(minWidth: 44, minHeight: 44) }
                .buttonStyle(.plain)
                .foregroundStyle(Color.accentColor)
                .accessibilityLabel("\(Ja.Outcomes.Enter.open): \(label)")
        }
        .sheet(isPresented: $isEntering) {
            EnterNumberSheet(label: label, unit: numbers.kpi.unit, today: numbers.today) { form in
                await store.enter(org: org, kpi: numbers.kpi, form: form)
            }
        }
    }

    private func toggleHistory() {
        if isOpen {
            store.hideHistory(org: org, kpi: numbers.kpi.id)
        } else {
            Task { await store.showHistory(org: org, kpi: numbers.kpi) }
        }
    }
}

/// Every number entered for a KPI, newest first, each with its day; one that a later entry for its day replaced is marked, not hidden (`History` in `KpiNumbers.tsx`).
struct GoalNumberHistory: View {
    let state: HistoryState
    let org: String
    let kpi: String
    let store: OutcomesStore

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            switch state {
            case .loading:
                SkeletonCard(lines: 2)
            case .failed(let reason):
                Text(Ja.Desk.loadFailed(reason)).font(.footnote).foregroundStyle(Theme.danger).wrapping()
            case .entries(let entries):
                if entries.isEmpty { Text(Ja.Outcomes.History.empty).font(.footnote).foregroundStyle(.secondary).wrapping() }
                ForEach(entries) { GoalHistoryRow(entry: $0) }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.Outcomes.History.title)
        .coveredWhenInactive()
    }
}

private struct GoalHistoryRow: View {
    let entry: NumberHistoryEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(entry.day).font(.subheadline.weight(.semibold))
                Text(entry.value).font(.subheadline)
            }
            Text("\(entry.source)・\(entry.enteredOn)").font(.caption).foregroundStyle(.secondary).wrapping()
            if let note = entry.note { Text(note).font(.caption).wrapping() }
            if entry.isReplaced { Text(Ja.Outcomes.History.replaced).font(.caption.italic()).foregroundStyle(.secondary).wrapping() }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .opacity(entry.isReplaced ? 0.7 : 1)
        .accessibilityElement(children: .combine)
    }
}
#endif
