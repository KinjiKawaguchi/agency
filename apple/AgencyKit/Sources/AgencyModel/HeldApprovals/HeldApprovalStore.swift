import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Approving one held change from this device: what the root's node holds of it is read and shown, and only once the owner confirms is an approval of exactly that signed and sent.
@MainActor
@Observable
public final class HeldApprovalStore {
    public enum Step: Equatable, Sendable {
        case reading
        /// What the owner is asked to approve, field for field.
        case confirm(HeldApprovalTerms)
        case sending(HeldApprovalTerms)
        case signed(HeldApproved)
        /// Why it did not go through, in the app's words. Trying again reads the terms again: the version they follow may have moved.
        case failed(String)
    }

    /// The change whose sheet is open.
    public struct Opened: Equatable, Identifiable, Sendable {
        public let item: RootChangeNotice.Item
        public let step: Step
        public var id: String { item.id }
    }

    public private(set) var opened: Opened?

    @ObservationIgnored private let approver: any HeldApprover
    /// Runs once the root's node may have signed the change, so that the inbox follows what the node now says.
    @ObservationIgnored private let afterSending: @MainActor () async -> Void
    /// Which opening the answers belong to: one that comes after its sheet was closed or read again changes nothing.
    @ObservationIgnored private var turn = 0

    public init(approver: any HeldApprover, afterSending: @escaping @MainActor () async -> Void = {}) {
        self.approver = approver
        self.afterSending = afterSending
    }

    /// Whether the change is offered for approval here: the root's node takes approvals of its kind, and this device keeps its key well enough for it.
    public func offers(_ item: RootChangeNotice.Item) -> Bool {
        guard let needed = item.leastCustody else { return false }
        return HeldApprovalRules.canApprove(with: approver.ownCustody, needing: needed)
    }

    /// Whether an approval is on its way, so that the sheet stays until the node has answered.
    public var isSending: Bool {
        if case .sending = opened?.step { true } else { false }
    }

    /// Opens the sheet of a change, or reads the terms of the open one again after a failure.
    public func open(_ item: RootChangeNotice.Item) async {
        guard offers(item), !isSending else { return }
        turn += 1
        let mine = turn
        opened = Opened(item: item, step: .reading)
        let step: Step
        do { step = .confirm(try await approver.terms(org: item.orgID, id: item.id)) } catch { step = .failed(Self.words(of: error)) }
        guard mine == turn else { return }
        opened = Opened(item: item, step: step)
    }

    /// Approves what the sheet shows. A confirmation the person cancelled leaves the sheet as it was.
    public func confirm() async {
        guard let opened, case .confirm(let terms) = opened.step else { return }
        self.opened = Opened(item: opened.item, step: .sending(terms))
        do {
            self.opened = Opened(item: opened.item, step: .signed(try await approver.approve(terms)))
        } catch where SigningFailure.isCancelled(error) {
            self.opened = Opened(item: opened.item, step: .confirm(terms))
            return
        } catch {
            self.opened = Opened(item: opened.item, step: .failed(Self.words(of: error)))
        }
        // An answer that was lost may still have signed the change: the inbox says what the node holds.
        await afterSending()
    }

    public func close() {
        guard !isSending else { return }
        turn += 1
        opened = nil
    }

    private static func words(of error: any Error) -> String {
        if case NodeError.http(401, _) = error { return Ja.HeldApproval.notHeld }
        return WriteFailure.tail(of: error)
    }
}

/// One line of the sheet: a field's name in the app's words, and its value as the node holds it, made printable.
public struct HeldApprovalLine: Equatable, Identifiable, Sendable {
    public let name: String
    public let value: String
    public var id: String { name }

    /// Every field the approval names but the handle, the org and the kind first: nothing the device signs of the change is left unsaid.
    public static func all(of terms: HeldApprovalTerms, org: String) -> [HeldApprovalLine] {
        let orgID = NodeLabel.shown(terms.org)
        return [
            HeldApprovalLine(name: Ja.HeldApproval.org, value: org == orgID ? orgID : "\(org)（\(orgID)）"),
            HeldApprovalLine(name: Ja.HeldApproval.kind, value: Ja.HeldApproval.name(of: terms.change.kind)),
        ] + terms.change.fields.map { HeldApprovalLine(name: Ja.HeldApproval.name(of: $0.field), value: value(of: $0)) }
    }

    private static func value(of entry: HeldChange.Entry) -> String {
        switch (entry.field, entry.value) {
        case (.keyCustody, .text(let word)): Ja.HeldApproval.custody(word)
        case (_, .text(let text)): NodeLabel.shown(text)
        case (_, .number(let number)): String(number)
        case (_, .texts(let words)): words.map(Ja.HeldApproval.custody).joined(separator: "、")
        }
    }
}
