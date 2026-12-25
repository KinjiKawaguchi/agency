import AgencyAPI
import Foundation
import Observation

/// Where the claims are read from and answered: the home node's Client API. `NodeClient` is the real one.
public protocol SeatClaimsSource: Sendable {
    func claims() async throws -> ClaimList
    func makeClaimLink(org: String, seat: String, email: String) async throws -> ClaimLink
    func confirmClaim(_ id: String, pairingCode: String) async throws -> ClaimConfirmation
    func rejectClaim(_ id: String) async throws
}

extension NodeClient: SeatClaimsSource {}

/// What is known of the claims that wait.
public enum ClaimsReading: Equatable, Sendable {
    /// The node has not answered.
    case loading
    case ready([WaitingClaim])
    /// The viewer is not the owner, or the node has no such list: nothing waits here to be shown.
    case notTheViewers
    case failed
}

/// How the owner's answer to a claim came out, where the claim is still listed: it waits for the root key's signature, or it was not sent or taken. An answer that did not come is neither.
public enum ClaimOutcome: Equatable, Sendable {
    case held
    case failed
}

/// Where a claim stands for the owner, which decides what its card says and offers.
public enum ClaimStanding: Equatable, Sendable {
    /// It waits for the owner's answer.
    case open
    /// It waits for the root key: no confirm is offered.
    case held
    /// The node's own prompt is on its screen: no confirm is offered.
    case asking
    /// It waits for the root key, and a confirm raises the node's prompt.
    case askable
}

/// What came of asking for a claim link.
public enum ClaimLinkResult: Equatable, Sendable {
    case made(ClaimLink)
    /// Said in these words.
    case refused(String)
    /// No answer came: the node may have made the link, so what it says now is read and nothing is said of the answer.
    case notKnown
}

extension WaitingClaim {
    /// What the owner's answer is kept under: the claim and the code it was sent with, so that it never stands for the next person on the seat.
    public var answerKey: String { "\(id)/\(pairingCode)" }

    /// Whether `change` is this claim's confirmation: of its seat, and of the key its person sent, since a confirmation held for an earlier person stays when that claim goes. The change
    /// names the key by its device id, `d-` and the pairing code without dashes.
    public func isConfirmed(by change: RootChangeRef) -> Bool {
        change.org == org && change.kind == "claimSeat" && change.member == seat && change.device == "d-" + pairingCode.replacingOccurrences(of: "-", with: "")
    }
}

/// The claims of the home node, for the settings' row 組織のメンバー: who waits, the owner's answers, and the links made. After each answer, whatever came of it, the claims and the people
/// are read again, since what was read may no longer be so.
@MainActor
@Observable
public final class SeatClaimsStore {
    public private(set) var reading = ClaimsReading.loading
    /// The claims an answer is being sent for.
    public private(set) var sending: Set<String> = []
    /// By `answerKey`.
    public private(set) var outcomes: [String: ClaimOutcome] = [:]
    @ObservationIgnored private let source: any SeatClaimsSource
    @ObservationIgnored private let people: OrgPeopleStore
    /// The read that was started last, which alone is shown.
    @ObservationIgnored private var newest = 0

    public init(source: any SeatClaimsSource, people: OrgPeopleStore) {
        self.source = source
        self.people = people
    }

    /// The claims as last read; none before the first answer.
    public var waiting: [WaitingClaim] {
        if case .ready(let claims) = reading { claims } else { [] }
    }

    /// Whether the node has its prompt up for one of the claims.
    public var isAsking: Bool { waiting.contains { $0.screenPrompt == .up } }

    /// Whether a claim link is offered for an open seat of `org`: where the node makes links and once the claims are read, for a seat no one waits for, since a newer link ends the claim
    /// made with the older one.
    public func isLinkable(seat: String, org: String, canInvite: Bool) -> Bool {
        guard canInvite, case .ready(let claims) = reading else { return false }
        return !claims.contains { $0.org == org && $0.seat == seat }
    }

    /// Where `claim` stands, with the changes `held` that its org lists as waiting for the root key.
    public func standing(of claim: WaitingClaim, held: [RootChangeRef]) -> ClaimStanding {
        switch claim.screenPrompt {
        case .up?: .asking
        case .ready?: .askable
        case .unknown?, nil: outcomes[claim.answerKey] == .held || held.contains(where: claim.isConfirmed(by:)) ? .held : .open
        }
    }

    /// Reads the claims. A read that fails leaves the claims that are shown; a claim that is gone may have made a member, so the people are read again then.
    public func refresh() async {
        newest += 1
        let mine = newest
        let came: ClaimsReading
        do {
            came = .ready(try await source.claims().claims)
        } catch NodeError.http(403, _), NodeError.http(404, _) {
            came = .notTheViewers
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            came = .failed
        }
        guard mine == newest else { return }
        if came == .failed, case .ready = reading { return }
        let before = waiting
        reading = came
        if case .ready = came, !before.allSatisfy({ old in waiting.contains { $0.answerKey == old.answerKey } }) { await people.refresh() }
    }

    /// Reads again after a failure, as if for the first time.
    public func retry() async {
        reading = .loading
        await refresh()
    }

    /// Reads the claims again and again while the node has its prompt up, so that the screen follows what is done at the node.
    public func followPrompt(pause: @Sendable () async throws -> Void = { try await Task.sleep(for: .seconds(2)) }) async {
        while isAsking {
            do { try await pause() } catch { return }
            await refresh()
        }
    }

    public func confirm(_ claim: WaitingClaim) async {
        await answer(claim) { try await $0.confirmClaim(claim.id, pairingCode: claim.pairingCode) == .held ? .held : nil }
    }

    public func reject(_ claim: WaitingClaim) async {
        await answer(claim) { try await $0.rejectClaim(claim.id); return nil }
    }

    /// One answer at a time for a claim.
    private func answer(_ claim: WaitingClaim, _ call: @Sendable (any SeatClaimsSource) async throws -> ClaimOutcome?) async {
        guard sending.insert(claim.id).inserted else { return }
        defer { sending.remove(claim.id) }
        outcomes[claim.answerKey] = nil
        do {
            outcomes[claim.answerKey] = try await call(source)
        } catch {
            if !Self.isAnswerLost(error) { outcomes[claim.answerKey] = .failed }
        }
        let readBefore = people.reads[claim.org, default: 0]
        await refresh()
        await people.refresh()
        // Once the people are read again, a held confirmation is what they list: the answer kept here says so no longer, so that one signed or refused since does not go on being said.
        if outcomes[claim.answerKey] == .held, people.reads[claim.org, default: 0] > readBefore { outcomes[claim.answerKey] = nil }
    }

    /// Asks for the claim link of an open seat. The link is handed to the caller and kept nowhere here.
    public func makeLink(org: String, seat: String, email: String) async -> ClaimLinkResult {
        do {
            return .made(try await source.makeClaimLink(org: org, seat: seat, email: email))
        } catch let refusal as CodedRefusal {
            return .refused(Ja.Settings.Members.linkRefused(code: refusal.code))
        } catch where Self.isAnswerLost(error) {
            await refresh()
            await people.refresh()
            return .notKnown
        } catch {
            return .refused(Ja.Settings.Members.linkFailed)
        }
    }

    /// Whether a write failed with no answer to say what became of it: the node did not answer, answered that it could not (a 5xx), or gave an answer the app cannot read. A refusal is an
    /// answer, and so is a sign-in that is over, which says the write was not taken.
    static func isAnswerLost(_ error: any Error) -> Bool {
        switch error {
        case NodeError.notSignedIn, NodeError.sessionExpired: false
        case NodeError.http(let status, _): status >= 500
        case NodeError.busy(let status, _, _): status >= 500
        case is CodedRefusal: false
        default: true
        }
    }
}
