import AgencyAPI
import Foundation
import Observation

/// Where a unit's budget change goes: the home node's Client API. `NodeClient` is the real one.
public protocol UnitBudgetChangeSource: Sendable {
    /// What the node says of itself, for the capability `unitBudgetChanges`.
    func about() async throws -> About
    /// Who the viewer is and what the root's node holds for them to sign (`rootChanges`).
    func me() async throws -> Me
    func setUnitBudget(org: String, unit: String, weeklyBudgetUsd: Int) async throws -> UnitBudgetChangeAnswer
    func clearUnitBudget(org: String, unit: String) async throws -> UnitBudgetChangeAnswer
}

extension NodeClient: UnitBudgetChangeSource {}

/// What a held change of a unit's budget says, as the owner's desk lists it (`rootChanges` of `/api/me`).
public enum UnitBudgetNotice: Equatable, Sendable {
    /// A `setUnitBudget` waiting for the owner's signature.
    case setting(Int)
    /// A `clearUnitBudget`.
    case removing
    /// A change of the unit's budget that the node held without saying to what.
    case unspecified

    /// What the notice says: the change that waits, and what stays until it is signed.
    public func sentence(budget: Int?) -> String {
        let change: String = switch self {
        case .setting(let amount): Ja.UnitBudgetEditor.setting(UnitWeekly.money(Double(amount)))
        case .removing: Ja.UnitBudgetEditor.removing
        case .unspecified: Ja.UnitBudgetEditor.waitingSignature
        }
        return change + (budget.map { Ja.UnitBudgetEditor.stays(UnitWeekly.money(Double($0))) } ?? Ja.UnitBudgetEditor.staysUnset)
    }
}

/// A unit's weekly budget set or taken away by the owner's app (`web/src/pages/org-chart/ui/tabs/budget/OwnerBudgetActions.tsx`): who may do it, what waits for the owner's signature, and what the node answered to
/// the last change. Only the owner on the node that holds the org's root key may; everyone else, and a node that does not list `unitBudgetChanges`, gets no control and is not asked again.
/// A change is held until the owner signs it (the usual case) and is never shown as made before the version is read.
@MainActor
@Observable
public final class UnitBudgetChangeStore {
    /// What is known of one org.
    struct Entry: Equatable {
        var isOwner = false
        var held: [RootChangeRef] = []
        var isRefused = false
    }

    /// What the node answered to the last change of a unit, and when (by the reads of `/api/me`): a held change waits at least until the next read.
    public struct Receipt: Equatable, Sendable {
        public let answer: UnitBudgetChangeAnswer
        /// The budget the change set; `nil` for one that took it away.
        public let value: Int?
        let readCount: Int
    }

    struct Key: Hashable {
        let org: String
        let unit: String
    }

    private(set) var entries: [String: Entry] = [:]
    public private(set) var receipts: [String: Receipt] = [:]
    public private(set) var failures: [String: String] = [:]
    public private(set) var sending: Set<String> = []
    /// How many times `/api/me` was read: a held change that was just sent waits for a read that is newer than it.
    private(set) var readCount = 0
    @ObservationIgnored private let source: any UnitBudgetChangeSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any UnitBudgetChangeSource) {
        self.source = source
    }

    static func key(_ org: String, _ unit: String) -> String { "\(org)/\(unit)" }

    /// Whether the viewer gets the controls for `org`: the owner of its root key, on a node that takes the change, and not refused.
    public func canChange(org: String) -> Bool {
        guard let entry = entries[org] else { return false }
        return entry.isOwner && !entry.isRefused
    }

    /// Reads what the node says of the viewer and of the changes it holds. A read already running for the org is not repeated.
    public func refresh(org: String) async {
        guard entries[org]?.isRefused != true, reading.insert(org).inserted else { return }
        defer { reading.remove(org) }
        do {
            guard try await source.about().has(.unitBudgetChanges) else {
                entries[org] = Entry(isRefused: true)
                return
            }
            let me = try await source.me()
            readCount += 1
            entries[org] = Entry(isOwner: me.guest == nil && me.orgs.contains { $0.id == org && $0.isRoot }, held: me.rootChanges.filter { $0.org == org })
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            entries[org] = Entry(isRefused: true)
        } catch {
            // A read that failed, was cancelled or found the sign-in over says nothing new: what was known stays, and the controls with it.
        }
    }

    /// A change of the unit's budget that waits for the owner's signature.
    public struct Pending: Equatable, Identifiable, Sendable {
        public let id: String
        public let notice: UnitBudgetNotice
    }

    /// The changes of the unit's budget that wait for the owner's signature, as the node holds them.
    public func notices(org: String, unit: String) -> [Pending] {
        (entries[org]?.held ?? []).compactMap { change in
            guard change.unit == unit else { return nil }
            switch change.kind {
            case "setUnitBudget": return Pending(id: change.id, notice: change.weeklyBudgetUsd.map(UnitBudgetNotice.setting) ?? .unspecified)
            case "clearUnitBudget": return Pending(id: change.id, notice: .removing)
            default: return nil
            }
        }
    }

    /// What the unit's page says waits: the changes the node holds, and until the desk has been read again the one just sent.
    public func pending(org: String, unit: String) -> [Pending] {
        let held = notices(org: org, unit: unit)
        guard held.isEmpty, isWaiting(org: org, unit: unit), let receipt = receipt(org: org, unit: unit) else { return held }
        return [Pending(id: "received", notice: receipt.value.map(UnitBudgetNotice.setting) ?? .removing)]
    }

    /// The change just sent, until a read of the desk has said whether the node holds it.
    public func receipt(org: String, unit: String) -> Receipt? { receipts[Self.key(org, unit)] }

    /// Whether a change of the unit's budget waits: the node holds one, or the one just sent is held and the desk has not been read since. The button that sends another is off meanwhile.
    public func isWaiting(org: String, unit: String) -> Bool {
        if !notices(org: org, unit: unit).isEmpty { return true }
        guard let receipt = receipt(org: org, unit: unit), receipt.answer.isHeld else { return false }
        return readCount <= receipt.readCount
    }

    public func isSending(org: String, unit: String) -> Bool { sending.contains(Self.key(org, unit)) }
    public func failure(org: String, unit: String) -> String? { failures[Self.key(org, unit)] }

    /// Sets the unit's budget to `value` whole dollars, or takes it away when `value` is `nil`. Returns whether the node took the change. A change is never sent twice at once.
    @discardableResult
    public func send(org: String, unit: String, value: Int?) async -> Bool {
        let key = Self.key(org, unit)
        guard sending.insert(key).inserted else { return false }
        defer { sending.remove(key) }
        failures[key] = nil
        do {
            let answer: UnitBudgetChangeAnswer
            if let value {
                answer = try await source.setUnitBudget(org: org, unit: unit, weeklyBudgetUsd: value)
            } else {
                answer = try await source.clearUnitBudget(org: org, unit: unit)
            }
            receipts[key] = Receipt(answer: answer, value: value, readCount: readCount)
            return true
        } catch where DeskStore.isCancelled(error) {
            return false
        } catch {
            failures[key] = Self.words(of: error)
            if case NodeError.http(let status, _) = error, status == 403 || status == 404 {
                var entry = entries[org] ?? Entry()
                entry.isRefused = true
                entries[org] = entry
            }
            return false
        }
    }

    /// The words of a change that failed: the node's own answer, and for a node that is busy, that it can be sent again.
    static func words(of error: any Error) -> String {
        switch error {
        case NodeError.http(503, _), NodeError.busy(503, _, _): Ja.UnitBudgetEditor.busy
        default: WriteFailure.tail(of: error)
        }
    }
}
