#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What 直し方 opens for a key the team does not take (the design of agency#2211): why this device cannot write to agents and, when another browser or app of the person
/// keeps its key in hardware, how to add this device again from it. Removing this device is never offered until the person says that such a device is at hand, and never
/// when there is none: removing it would leave nothing that can add it again.
struct CustodyFixSheet: View {
    let store: DevicesStore
    /// `この iPhone`, `この iPad` or `この Mac`.
    let device: String
    /// Shows the list of signing browsers and apps; `nil` offers no link to it.
    var onOpenList: (() -> Void)?
    let onClose: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                HStack { Spacer(); IconButton(name: .close, word: Ja.Desk.close, action: onClose) }
                CustodyFixPanel(store: store, device: device, onOpenList: onOpenList, onClose: onClose)
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.bottom, Theme.gutter)
        }
        .task { await store.refresh() }
        .presentationDetents([.medium, .large])
        .roundSheet()
    }
}

/// What the sheet says: why, the question of which device is at hand, and what follows from the answer.
struct CustodyFixPanel: View {
    let store: DevicesStore
    let device: String
    var onOpenList: (() -> Void)?
    let onClose: () -> Void
    /// What the person said of the devices that can add this one again, once asked.
    @State private var answer: CustodyFixAnswer
    @State private var isConfirming = false

    /// - Parameter answer: what has been said when the panel first draws; asking, for the person who has said nothing.
    init(store: DevicesStore, device: String, onOpenList: (() -> Void)? = nil, answer: CustodyFixAnswer = .asking, onClose: @escaping () -> Void) {
        self.store = store
        self.device = device
        self.onOpenList = onOpenList
        self.onClose = onClose
        _answer = State(initialValue: answer)
    }

    var body: some View { content }

    @ViewBuilder
    private var content: some View {
        if let fix = store.custodyFix {
            if !fix.hasOther {
                notNow(Ja.Talk.Refusal.Fix.noneRegistered, then: Ja.Talk.Refusal.Fix.addOneFirst(device), pointer: nil, showsList: true)
            } else {
                switch answer {
                case .asking: asking(fix)
                case .notAtHand:
                    notNow(
                        Ja.Talk.Refusal.Fix.removeLeavesNone(device), then: Ja.Talk.Refusal.Fix.keepsWorking(device),
                        pointer: fix.others.count == 1 ? Ja.Talk.Refusal.Fix.comeBack(fix.others[0].label) : Ja.Talk.Refusal.Fix.comeBackWithOneOfThem, showsList: false
                    )
                case .atHand(let id):
                    if let other = fix.others.first(where: { $0.id == id }) { steps(fix, other) }
                }
            }
        } else if let failure = store.loadFailure {
            FailedRegion(what: Ja.Devices.title, why: failure) { Task { await store.refresh() } }
        } else {
            Text(Ja.Talk.Refusal.Fix.reading).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    // MARK: Asking

    /// Why, how, the devices that can add this one again, and whether one is at hand.
    private func asking(_ fix: CustodyFix) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Talk.Refusal.Fix.title(device)).font(.title3.weight(.semibold)).wrapping()
            Text(Ja.Talk.Refusal.Fix.why(device)).font(.subheadline).wrapping()
            Text(Ja.Talk.Refusal.Fix.how(device)).font(.subheadline).wrapping()
            if fix.others.count == 1, let only = fix.others.first {
                HStack(spacing: 8) {
                    Icon(.check, size: 16).foregroundStyle(.secondary)
                    Text(only.label).font(.subheadline.weight(.semibold)).wrapping()
                }
                oneAtHand(only)
            } else {
                severalAtHand(fix)
            }
        }
    }

    private func oneAtHand(_ other: CustodyFix.Other) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.Talk.Refusal.Fix.isAtHand(other.label)).font(.subheadline.weight(.semibold)).wrapping()
            HStack(spacing: 8) {
                Button(Ja.Talk.Refusal.Fix.yes) { answer = .atHand(other.id) }
                Button(Ja.Talk.Refusal.Fix.no) { answer = .notAtHand }
            }
            .buttonStyle(.bordered)
            .font(.subheadline)
        }
    }

    private func severalAtHand(_ fix: CustodyFix) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.Talk.Refusal.Fix.whichIsAtHand).font(.subheadline.weight(.semibold)).wrapping()
            ForEach(fix.others) { other in choice(other.label, hasCheck: true) { answer = .atHand(other.id) } }
            choice(Ja.Talk.Refusal.Fix.noneAtHand, hasCheck: false) { answer = .notAtHand }
        }
    }

    /// A row with a ring, as the person's pick of what is at hand; a device that keeps its key in hardware has the check.
    private func choice(_ words: String, hasCheck: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 10) {
                Circle().strokeBorder(Theme.hairline, lineWidth: 1.5).frame(width: 18, height: 18)
                Text(words).font(.subheadline).wrapping()
                if hasCheck { Icon(.check, size: 16).foregroundStyle(.secondary) }
            }
            .frame(minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    // MARK: Not now

    /// No device at hand, or none to add this one again: the amber line says why not to remove it, and nothing here removes it.
    private func notNow(_ amber: String, then words: String, pointer: String?, showsList: Bool) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Talk.Refusal.Fix.notNowTitle).font(.title3.weight(.semibold)).wrapping()
            Text(amber).font(.subheadline).foregroundStyle(Theme.warning).wrapping().padding(.leading, 10)
                .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
            Text(words).font(.subheadline).wrapping()
            if let pointer { Text(pointer).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            if showsList, let onOpenList {
                Button(Ja.Talk.Refusal.Fix.toTheList) {
                    onClose()
                    onOpenList()
                }
                .buttonStyle(.bordered)
                .font(.subheadline)
            }
        }
    }

    // MARK: Steps

    /// What to do with the device that is at hand: open it, remove this one, add it again from there. Each of the orgs this device would not come back to is named.
    private func steps(_ fix: CustodyFix, _ other: CustodyFix.Other) -> some View {
        let leftOut = fix.leftOut(by: other)
        let isRemoved = store.didRemoveThisDevice
        return VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Talk.Refusal.Fix.stepsTitle).font(.title3.weight(.semibold)).wrapping()
            if !leftOut.isEmpty {
                Text(Ja.Talk.Refusal.Fix.returnsOnly(fix.returnsTo(by: other).joined(separator: "、"), left: leftOut.joined(separator: "、")))
                    .font(.subheadline).foregroundStyle(Theme.warning).wrapping().padding(.leading, 10)
                    .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
            }
            step(Ja.Talk.Refusal.Fix.open(other.label), detail: Ja.Talk.Refusal.Fix.confirmsThere(other.label))
            removeStep(fix, isDone: isRemoved)
            step(Ja.Talk.Refusal.Fix.addAgain(from: other.label), detail: Ja.Talk.Refusal.Fix.compare(device, other.label), isDimmed: !isRemoved)
        }
    }

    private func step(_ words: String, detail: String, isDimmed: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(words).font(.subheadline.weight(.semibold)).wrapping()
            Text(detail).font(.footnote).foregroundStyle(.secondary).wrapping()
        }
        .opacity(isDimmed ? 0.45 : 1)
    }

    /// The step that removes this device: the word button asks for the confirmation the devices list asks for too, and says what became of the removal.
    private func removeStep(_ fix: CustodyFix, isDone: Bool) -> some View {
        let row = fix.thisDevice
        return VStack(alignment: .leading, spacing: 6) {
            let isAsked = !isDone && !store.removing.contains(row.id) && store.removalNotes[row.id] == nil
            // The step is the button while it can be pressed, and its words after.
            if !isAsked { Text(Ja.Talk.Refusal.Fix.remove(device)).font(.subheadline.weight(.semibold)).wrapping() }
            if store.removing.contains(row.id) {
                Text(Ja.Devices.Remove.removing).font(.footnote).foregroundStyle(.secondary)
            } else if let note = store.removalNotes[row.id] {
                Text(note).font(.footnote).foregroundStyle(.secondary).wrapping()
            } else if isAsked {
                Button(role: .destructive) { isConfirming = true } label: { Text(Ja.Talk.Refusal.Fix.remove(device)) }
                    .buttonStyle(.bordered)
                    .font(.subheadline)
            }
            Text(Ja.Talk.Refusal.Fix.removeLeaves(device, orgs: row.orgs.joined(separator: "、"))).font(.footnote).foregroundStyle(.secondary).wrapping()
            if let failure = store.removalFailures[row.id] {
                Text(failure).font(.footnote).foregroundStyle(Theme.danger).wrapping()
            }
        }
        .sheet(isPresented: $isConfirming) {
            if let plan = store.removalPlan(for: row) {
                RemovalConfirmation(plan: plan) {
                    isConfirming = false
                    Task { await store.remove(row) }
                } onCancel: {
                    isConfirming = false
                }
            }
        }
    }
}

/// What the person has said of the devices that could add this one again.
enum CustodyFixAnswer: Equatable {
    case asking
    /// None of them is at hand.
    case notAtHand
    /// This one is at hand, by its device id.
    case atHand(String)
}
#endif
