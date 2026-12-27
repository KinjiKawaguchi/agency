#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// Under the weekly budget, for the owner of the org's root key (`web/src/pages/org-chart/ui/tabs/budget/OwnerBudgetActions.tsx`): the changes that wait for the owner's signature and what stays until they are signed,
/// the units the change leaves over their budget, and the button that opens the sheet. Nothing is drawn for anyone else.
struct UnitBudgetChangeControls: View {
    let change: UnitBudgetChangeStore
    let budgets: UnitBudgetsStore
    let org: String
    let unit: String
    let tree: UnitTree

    @State private var isSheetOpen = false
    @State private var exceeded: [UnitBudgetExceeded] = []
    /// How many changes the node took since this screen came up: the sheet goes away with it, so the haptic is the control's.
    @State private var changesTaken = 0

    private var answer: UnitBudgets? { budgets.entries[org]?.answer }
    private var cap: Int? { answer?.units.first { $0.unit == unit }?.capUsd }
    private var parent: UnitBudgetDraft.Parent? { answer.flatMap { UnitBudgetDraft.parent(of: unit, in: tree, budgets: $0) } }
    private var isWaiting: Bool { change.isWaiting(org: org, unit: unit) }

    var body: some View {
        if change.canChange(org: org), answer != nil {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                ForEach(change.pending(org: org, unit: unit)) { pending in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(pending.notice.sentence(budget: cap)).font(.subheadline).wrapping()
                        Text(Ja.UnitBudgetEditor.inInbox).font(.subheadline).foregroundStyle(.secondary).wrapping()
                    }
                    .notice(Theme.warning)
                    .accessibilityElement(children: .combine)
                }
                if let receipt = change.receipt(org: org, unit: unit), isWaiting || !receipt.answer.isHeld {
                    ForEach(exceeded) { row in exceededNotice(row, isHeld: receipt.answer.isHeld) }
                }
                if parent != nil {
                    Button(cap == nil ? Ja.UnitBudgetEditor.setBudget : Ja.UnitBudgetEditor.editBudget) { isSheetOpen = true }
                        .buttonStyle(.bordered)
                        .disabled(isWaiting)
                }
            }
            .sheet(isPresented: $isSheetOpen) { sheet }
            .haptic(trigger: changesTaken) { _, _ in .success }
            .haptic(trigger: change.failure(org: org, unit: unit)) { HapticMoment.failureAppeared(from: $0, to: $1) }
        }
    }

    private func exceededNotice(_ row: UnitBudgetExceeded, isHeld: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(row.label).font(.subheadline).wrapping()
            Text(row.title(isHeld: isHeld)).font(.subheadline.weight(.semibold)).wrapping()
            if let detail = row.detail(isHeld: isHeld) { Text(detail).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        }
        .notice(Theme.danger)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var sheet: some View {
        if let parent, let label = tree.units[unit]?.label {
            UnitBudgetSheet(
                unitLabel: label, current: cap, parent: parent, failure: change.failure(org: org, unit: unit), isSending: change.isSending(org: org, unit: unit),
                onSend: { value in Task { await send(value) } }, onCancel: { isSheetOpen = false }
            )
        }
    }

    /// Sends the change; when the node took it the sheet goes, the units it leaves over are said from the budgets read before it, and a signed one is read again at once.
    private func send(_ value: Int?) async {
        let before = answer
        guard await change.send(org: org, unit: unit, value: value), let receipt = change.receipt(org: org, unit: unit) else { return }
        if let before {
            exceeded = UnitBudgetExceeded.rows(named: receipt.answer.exceeded, changing: unit, to: value, in: tree, budgets: before)
        }
        isSheetOpen = false
        changesTaken += 1
        await change.refresh(org: org)
        if !receipt.answer.isHeld { await budgets.refresh(org: org) }
    }
}

/// The sheet of a unit's weekly budget: the amount in whole US dollars, what stands above the unit, and the ways to send the change, send it away, or go back.
struct UnitBudgetSheet: View {
    let unitLabel: String
    let current: Int?
    let parent: UnitBudgetDraft.Parent
    let failure: String?
    let isSending: Bool
    /// `nil` takes the budget away.
    let onSend: (Int?) -> Void
    let onCancel: () -> Void

    @State private var draft: String
    @State private var isTouched = false
    @FocusState private var isFocused: Bool

    init(unitLabel: String, current: Int?, parent: UnitBudgetDraft.Parent, failure: String?, isSending: Bool, onSend: @escaping (Int?) -> Void, onCancel: @escaping () -> Void) {
        self.unitLabel = unitLabel
        self.current = current
        self.parent = parent
        self.failure = failure
        self.isSending = isSending
        self.onSend = onSend
        self.onCancel = onCancel
        _draft = State(initialValue: current.map(String.init) ?? "")
    }

    private var amount: Int? { UnitBudgetDraft.amount(of: draft) }

    var body: some View {
        // The sheet scrolls, so that at the largest text sizes the buttons under the field can be reached with the number pad up; the pad has no return key, so a drag dismisses it.
        ScrollView {
            content
        }
        .scrollDismissesKeyboard(.interactively)
        .presentationDetents([.medium, .large])
        .roundSheet()
        .onAppear { isFocused = true }
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.UnitBudgetEditor.sheetTitle(unitLabel)).font(.title3.weight(.semibold)).wrapping()
            Text(Ja.UnitBudgetEditor.input).font(.subheadline).foregroundStyle(.secondary).wrapping()
            field
            if isTouched, amount == nil { Text(Ja.UnitBudgetEditor.invalid).font(.subheadline).foregroundStyle(Theme.danger).wrapping() }
            Text(parent.sentence).font(.subheadline).foregroundStyle(.secondary).wrapping()
            if let notice = parent.notice(for: amount) { Text(notice).font(.subheadline).wrapping().notice(Theme.warning) }
            if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
            buttons
        }
        .padding(Theme.gutter)
    }

    private var field: some View {
        TextField("", text: $draft)
            .focused($isFocused)
            .roundField(focused: $isFocused)
            .disabled(isSending)
            .onChange(of: draft) { isTouched = true }
            .accessibilityLabel(Ja.UnitBudgetEditor.input)
            #if os(iOS)
            .keyboardType(.numberPad)
            #endif
    }

    private var buttons: some View {
        VStack(spacing: 8) {
            Button { onSend(amount) } label: { Text(Ja.UnitBudgetEditor.request).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(isSending || !UnitBudgetDraft.canSend(amount: amount, current: current))
            Button(action: onCancel) { Text(Ja.UnitBudgetEditor.cancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(isSending)
            if current != nil {
                Button(role: .destructive) { onSend(nil) } label: { Text(Ja.UnitBudgetEditor.remove).frame(maxWidth: .infinity) }
                    .buttonStyle(.plain)
                    .foregroundStyle(Theme.danger)
                    .disabled(isSending)
            }
        }
    }
}
#endif
