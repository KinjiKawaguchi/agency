import AgencyAPI
import Foundation
import Observation

/// Where the unit budgets read from: the home node's Client API. `NodeClient` is the real one.
public protocol UnitBudgetsSource: Sendable {
    /// What the node says of itself, for the capability `unitBudgets`.
    func about() async throws -> About
    func unitBudgets(org: String) async throws -> UnitBudgets
}

extension NodeClient: UnitBudgetsSource {}

/// Why an answer cannot be drawn.
enum UnitBudgetsError: Error, LocalizedError {
    case otherOrg
    var errorDescription: String? { Ja.UnitBudget.otherOrg }
}

/// The weekly budget of each unit of an org, as the 予算 tab of a unit's page draws it: read for the org that is shown, and asked again only while it is.
///
/// A node that does not list `unitBudgets`, and an answer of 403 or 404, mean the tab has nothing to show for the org: it is not offered and the org is not asked again. A read that fails
/// keeps what was read before, with the reason. The answer is business data: in memory only, never written to the disk, a notification or a log.
@MainActor
@Observable
public final class UnitBudgetsStore {
    /// What is known of one org.
    public struct Entry: Equatable, Sendable {
        public var answer: UnitBudgets?
        /// Why the last read failed; `nil` when it worked.
        public var failure: String?
        /// The node has nothing to tell of this org's budgets (it does not list the capability, or refused or does not know the org).
        public var isRefused = false
    }

    public private(set) var entries: [String: Entry] = [:]
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false

    @ObservationIgnored private let source: any UnitBudgetsSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any UnitBudgetsSource) {
        self.source = source
    }

    /// Whether the tab is offered for an org: not until the node has answered, not where it has nothing to tell, and where a read failed before any worked, offered with its failure.
    public func access(of org: String) -> TabAccess {
        guard let entry = entries[org] else { return needsSignIn ? .unknown : .loading }
        if entry.isRefused { return .none }
        return entry.answer == nil ? .unknown : .available
    }

    /// Reads the org's budgets. A read already running for the org is not repeated.
    public func refresh(org: String) async {
        guard entries[org]?.isRefused != true, reading.insert(org).inserted else { return }
        defer { reading.remove(org) }
        do {
            guard try await source.about().has(.unitBudgets) else {
                entries[org] = Entry(isRefused: true)
                return
            }
            let answer = try await source.unitBudgets(org: org)
            needsSignIn = false
            // An answer about another org is not this org's budget.
            guard answer.org == org else { throw UnitBudgetsError.otherOrg }
            entries[org] = Entry(answer: answer)
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            entries[org] = Entry(isRefused: true)
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = entries[org] ?? Entry()
            entry.failure = DeskStore.reason(error)
            entries[org] = entry
        }
    }
}

/// What the frame of a unit's 予算 tab holds.
public enum UnitBudgetBody: Equatable, Sendable {
    /// The first read is awaited: the heading stays and only the amounts are bars.
    case loading
    case weekly(UnitWeekly)
    /// The read failed, or its answer has no row for the unit: the sentence of the failure and a way to read again.
    case failed(String)
    /// The Access sign-in has ended.
    case signInEnded
}

extension UnitBudgetsStore {
    public func body(of unit: String, in org: String) -> UnitBudgetBody {
        if needsSignIn { return .signInEnded }
        guard let entry = entries[org] else { return .loading }
        if let answer = entry.answer {
            // A row the answer lacks is a read that cannot be drawn, never a budget of nothing.
            return UnitWeekly.of(unit: unit, in: answer).map { .weekly($0) } ?? .failed(Ja.UnitBudget.noRow)
        }
        return entry.failure.map { .failed($0) } ?? .loading
    }
}

/// What the allocation region of a unit's 予算 tab holds.
public enum UnitAllocationBody: Equatable, Sendable {
    case loading
    case allocation(UnitAllocation)
    case failed(String)
    case signInEnded
}

extension UnitBudgetsStore {
    public func allocation(of unit: String, in tree: UnitTree, org: String) -> UnitAllocationBody {
        if needsSignIn { return .signInEnded }
        guard let entry = entries[org] else { return .loading }
        if let answer = entry.answer {
            return UnitAllocation.of(unit: unit, in: tree, budgets: answer).map { .allocation($0) } ?? .failed(Ja.UnitBudget.noRow)
        }
        return entry.failure.map { .failed($0) } ?? .loading
    }
}
