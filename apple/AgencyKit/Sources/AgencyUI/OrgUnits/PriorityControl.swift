#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The priority of a task in its detail (`PriorityRow.tsx`): a choice of five where the board gave the task a place for it and the node takes priorities, with the entry that clears
/// the task's own value when it has one, the value as it is now, and a line that says when the work is not handed out. A pick is
/// signed by this device and kept like any decision; the row shows the new value only when the node's answer says it, and says meanwhile that the decision is on its way. Where it cannot be
/// changed it says so, only when that is known; where it is not known yet it says nothing.
struct PriorityControl: View {
    let task: UnitTask
    let current: TicketPriority?
    let org: String
    let store: TicketsStore

    var body: some View {
        content
            // The node's answer to a pick is felt: kept, or refused. (The menu's own choice is felt by the system.)
            .haptic(trigger: store.keptPriorityLine(of: task, in: org, now: Date()) != nil) { HapticMoment.becameTrue(from: $0, to: $1) }
            .haptic(trigger: store.priorityFailure(of: task)) { HapticMoment.failureAppeared(from: $0, to: $1) }
    }

    private var content: some View {
        let words = Ja.UnitTasks.priority(current)
        return VStack(alignment: .leading, spacing: 2) {
            switch store.priorityAvailability(of: task) {
            case .choosable: menu(words: words)
            case .cannotChange:
                PriorityValue(priority: current, words: words)
                Text(Ja.UnitTasks.Detail.cannotChange).font(.caption).foregroundStyle(.secondary).wrapping()
            case .unknown: PriorityValue(priority: current, words: words)
            }
            if TaskPriorityRow.isNotHandedOut(task.ticket) {
                Text(Ja.UnitTasks.Detail.notHandedOut).font(.caption).foregroundStyle(.secondary).wrapping()
            }
            if let line = store.keptPriorityLine(of: task, in: org, now: Date()) {
                Text(line).font(.caption).foregroundStyle(.secondary).wrapping()
            } else if let failure = store.priorityFailure(of: task) {
                Text(failure).font(.caption).foregroundStyle(Theme.danger).wrapping()
            }
        }
    }

    private func menu(words: String) -> some View {
        Menu {
            ForEach(PriorityChoice.inDetail) { choice in
                Button {
                    Task { await store.setPriority(choice, of: task, in: org) }
                } label: {
                    if choice.priority == current { Label(Ja.UnitTasks.priority(choice.priority), systemImage: "checkmark") } else { Text(Ja.UnitTasks.priority(choice.priority)) }
                }
            }
            if let entry = TaskPriorityRow.clearEntry(of: task) {
                Divider()
                Button(entry, role: .destructive) { Task { await store.setPriority(.clear, of: task, in: org) } }
            }
        } label: {
            HStack(spacing: 6) {
                PriorityIcon(priority: current).accessibilityHidden(true)
                Text(words).font(.subheadline)
                Image(systemName: "chevron.up.chevron.down").font(.caption2).foregroundStyle(.secondary).accessibilityHidden(true)
            }
            .frame(minHeight: 44, alignment: .leading)
        }
        .disabled(store.isSettingPriority(of: task))
        .accessibilityLabel(Ja.UnitTasks.Detail.priority)
        .accessibilityValue(words)
    }
}
#endif
