import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

/// A transport that broke before the answer.
private struct CutOff: Error {}

/// Holds a call until it is opened.
private actor Gate {
    private var waiters: [CheckedContinuation<Void, Never>] = []
    private var isOpen = false
    func wait() async {
        if !isOpen { await withCheckedContinuation { waiters.append($0) } }
    }
    func open() {
        isOpen = true
        waiters.forEach { $0.resume() }
        waiters = []
    }
}

private final class ScriptedClaims: SeatClaimsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _list: Result<[WaitingClaim], Error> = .success([])
    private var _confirmed: Result<ClaimConfirmation, Error> = .success(.signed)
    private var _rejected: Error?
    private var _link: Result<ClaimLink, Error> = .success(ClaimLink(link: "https://work.example.com/claim#c", localOnly: false))
    private var _asked: [String] = []
    private var _gate: Gate?
    private var _listGate: Gate?
    var asked: [String] { lock.withLock { _asked } }
    func set(list: Result<[WaitingClaim], Error>) { lock.withLock { _list = list } }
    func set(confirmed: Result<ClaimConfirmation, Error>) { lock.withLock { _confirmed = confirmed } }
    func set(rejected: Error) { lock.withLock { _rejected = rejected } }
    func set(link: Result<ClaimLink, Error>) { lock.withLock { _link = link } }
    /// Holds the next confirm alone, so that a second one that should not be sent is seen rather than waited for.
    func hold(with gate: Gate) { lock.withLock { _gate = gate } }
    /// Holds the next read of the list, which answers what was set when it was asked.
    func holdList(with gate: Gate) { lock.withLock { _listGate = gate } }

    func claims() async throws -> ClaimList {
        let (answer, gate) = lock.withLock {
            _asked.append("list")
            defer { _listGate = nil }
            return (_list, _listGate)
        }
        await gate?.wait()
        return ClaimList(claims: try answer.get())
    }
    func makeClaimLink(org: String, seat: String, email: String) async throws -> ClaimLink {
        try lock.withLock { _asked.append("link \(org) \(seat) \(email)"); return try _link.get() }
    }
    func confirmClaim(_ id: String, pairingCode: String) async throws -> ClaimConfirmation {
        let gate = lock.withLock {
            _asked.append("confirm \(id) \(pairingCode)")
            defer { _gate = nil }
            return _gate
        }
        await gate?.wait()
        return try lock.withLock { try _confirmed.get() }
    }
    func rejectClaim(_ id: String) async throws {
        try lock.withLock { _asked.append("reject \(id)"); if let _rejected { throw _rejected } }
    }
}

private final class ScriptedMembers: OrgPeopleSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _answer: Result<OrgPeopleAnswer, Error> = .success(OrgPeopleAnswer(org: "acme", members: []))
    private var _reads = 0
    var reads: Int { lock.withLock { _reads } }
    func set(_ answer: Result<OrgPeopleAnswer, Error>) { lock.withLock { _answer = answer } }
    func me() async throws -> Me {
        let json = #"{"account":{"id":"a","label":"A","fingerprint":"f"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[]}]}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }
    func orgPeople(org: String) async throws -> OrgPeopleAnswer {
        try lock.withLock { _reads += 1; return try _answer.get() }
    }
    func orgChart(org: String) async throws -> OrgChartAnswer { throw NodeError.http(status: 404, message: nil) }
}

@MainActor
@Suite("The claims that wait and the links made")
struct SeatClaimsStoreTests {
    private let source = ScriptedClaims()
    private let members = ScriptedMembers()

    private func store() -> (SeatClaimsStore, OrgPeopleStore) {
        let people = OrgPeopleStore(source: members)
        return (SeatClaimsStore(source: source, people: people), people)
    }

    private func claim(_ seat: String = "finance", org: String = "acme", code: String = "1234-5678", prompt: ScreenPrompt? = nil) -> WaitingClaim {
        WaitingClaim(id: "\(org).\(seat)", org: org, seat: seat, seatLabel: "Finance", deviceLabel: "Firefox", pairingCode: code, screenPrompt: prompt)
    }

    private func change(_ seat: String = "finance", kind: String = "claimSeat", device: String = "d-12345678", org: String = "acme") -> RootChangeRef {
        RootChangeRef(id: "h-1", org: org, receivedAt: "2026-12-25T09:00:00Z", kind: kind, member: seat, device: device)
    }

    @Test("nothing is known before the node answers; a list it refuses is none to show, and one that fails is said, until a list is read, which a later failure keeps")
    func reading() async {
        let (store, _) = store()
        #expect(store.reading == .loading && store.waiting.isEmpty)
        source.set(list: .failure(NodeError.http(status: 403, message: nil)))
        await store.refresh()
        #expect(store.reading == .notTheViewers)
        source.set(list: .failure(NodeError.http(status: 404, message: nil)))
        await store.refresh()
        #expect(store.reading == .notTheViewers)
        source.set(list: .failure(NodeError.http(status: 502, message: nil)))
        await store.refresh()
        #expect(store.reading == .failed)
        source.set(list: .success([claim()]))
        await store.retry()
        #expect(store.reading == .ready([claim()]))
        source.set(list: .failure(NodeError.http(status: 502, message: nil)))
        await store.refresh()
        #expect(store.reading == .ready([claim()]), "what is on screen stays")
    }

    @Test("a claim is held when the org lists the confirmation of its seat and its key, and not one of another seat, key, org or kind")
    func held() {
        let (store, _) = store()
        #expect(store.standing(of: claim(), held: []) == .open)
        #expect(store.standing(of: claim(), held: [change()]) == .held)
        for other in [change("sales"), change(device: "d-00000000"), change(org: "lab"), change(kind: "addDevice")] {
            #expect(store.standing(of: claim(), held: [other]) == .open)
        }
    }

    @Test("the node's prompt decides what a held claim offers: none while it is up, a confirm when one would raise it")
    func prompt() {
        let (store, _) = store()
        #expect(store.standing(of: claim(prompt: .up), held: [change()]) == .asking)
        #expect(store.standing(of: claim(prompt: .ready), held: [change()]) == .askable)
        #expect(store.standing(of: claim(prompt: .unknown), held: [change()]) == .held)
    }

    @Test("a link is offered once the claims are read, where the node makes links, for a seat of the org that no one waits for")
    func linkable() async {
        let (store, _) = store()
        #expect(!store.isLinkable(seat: "sales", org: "acme", canInvite: true), "not before the claims are read")
        source.set(list: .success([claim("finance"), claim("sales", org: "lab")]))
        await store.refresh()
        #expect(store.isLinkable(seat: "sales", org: "acme", canInvite: true))
        #expect(!store.isLinkable(seat: "finance", org: "acme", canInvite: true), "someone waits for it")
        #expect(!store.isLinkable(seat: "sales", org: "acme", canInvite: false))
    }

    @Test("a confirm is sent with the code the owner saw, and the claims and the people are read again")
    func confirm() async {
        let (store, _) = store()
        await store.confirm(claim())
        #expect(source.asked == ["confirm acme.finance 1234-5678", "list"])
        #expect(members.reads == 1 && store.outcomes.isEmpty && store.sending.isEmpty)
    }

    @Test("a held confirmation is said until the people are read again, which list it from then on")
    func heldAnswer() async {
        let (store, _) = store()
        source.set(confirmed: .success(.held))
        members.set(.failure(NodeError.http(status: 503, message: nil)))
        await store.confirm(claim())
        #expect(store.standing(of: claim(), held: []) == .held, "the people could not be read: the answer is all that says it")
        members.set(.success(OrgPeopleAnswer(org: "acme", members: [])))
        await store.confirm(claim())
        #expect(store.outcomes.isEmpty, "read again, and the change is not listed: signed or refused since")
    }

    @Test("a refusal is said, a sign-in that is over too, and an answer that did not come is not")
    func failures() async {
        let (store, _) = store()
        source.set(confirmed: .failure(NodeError.http(status: 409, message: nil)))
        await store.confirm(claim())
        #expect(store.outcomes[claim().answerKey] == .failed)
        source.set(confirmed: .failure(NodeError.sessionExpired))
        await store.confirm(claim())
        #expect(store.outcomes[claim().answerKey] == .failed)
        for lost in [NodeError.http(status: 502, message: nil), NodeError.busy(status: 503, message: nil, retryAfter: 1), CutOff()] as [any Error] {
            source.set(confirmed: .failure(lost))
            await store.confirm(claim())
            #expect(store.outcomes.isEmpty, "\(lost)")
        }
    }

    @Test("a second press while the first is being sent sends nothing")
    func once() async {
        let (store, _) = store()
        let gate = Gate()
        source.hold(with: gate)
        let first = Task { await store.confirm(claim()) }
        while source.asked.isEmpty { await Task.yield() }
        #expect(store.sending == ["acme.finance"])
        await store.confirm(claim())
        await store.reject(claim())
        #expect(source.asked == ["confirm acme.finance 1234-5678"])
        await gate.open()
        await first.value
        #expect(store.sending.isEmpty)
    }

    @Test("a refusal of a claim is sent, and one that is not taken is said")
    func reject() async {
        let (store, _) = store()
        await store.reject(claim())
        #expect(source.asked == ["reject acme.finance", "list"] && store.outcomes.isEmpty)
        source.set(rejected: NodeError.http(status: 404, message: nil))
        await store.reject(claim())
        #expect(store.outcomes[claim().answerKey] == .failed)
    }

    @Test("a claim that is gone may have made a member, so the people are read again; one that stays reads nothing")
    func gone() async {
        let (store, _) = store()
        source.set(list: .success([claim()]))
        await store.refresh()
        await store.refresh()
        #expect(members.reads == 0)
        source.set(list: .success([]))
        await store.refresh()
        #expect(members.reads == 1)
    }

    @Test("an older read that finishes after a newer one does not replace it")
    func olderRead() async {
        let (store, _) = store()
        let gate = Gate()
        source.set(list: .success([claim()]))
        source.holdList(with: gate)
        let older = Task { await store.refresh() }
        while source.asked.isEmpty { await Task.yield() }
        source.set(list: .success([claim(code: "8765-4321")]))
        await store.refresh()
        await gate.open()
        await older.value
        #expect(store.waiting == [claim(code: "8765-4321")])
    }

    @Test("the claims are read again while the node has its prompt up, and no longer once it has not")
    func followPrompt() async {
        let (store, _) = store()
        source.set(list: .success([claim(prompt: .up)]))
        await store.refresh()
        let source = source
        let waiting = claim()
        await store.followPrompt(pause: {
            if source.asked.count == 3 { source.set(list: .success([waiting])) }
        })
        #expect(source.asked.count == 4 && !store.isAsking)
    }

    @Test("a link is handed to the caller; a refused address is said by its code, and after no answer the node is read again")
    func link() async {
        let (store, _) = store()
        #expect(await store.makeLink(org: "acme", seat: "finance", email: "carol@example.com") == .made(ClaimLink(link: "https://work.example.com/claim#c", localOnly: false)))
        #expect(source.asked == ["link acme finance carol@example.com"])
        let words: [(String, String)] = [
            ("claimEmailIsOwner", "そのアドレスは、ノードの管理者のアドレスです。"), ("claimEmailIsGuest", "そのアドレスは、すでにゲストとして登録されています。"),
            ("invalid", "メールアドレスの形ではありません。"), ("somethingNew", "作成できませんでした。"),
        ]
        for (code, said) in words {
            source.set(link: .failure(CodedRefusal(status: 409, code: code)))
            #expect(await store.makeLink(org: "acme", seat: "finance", email: "carol@example.com") == .refused(said))
        }
        source.set(link: .failure(NodeError.http(status: 403, message: nil)))
        #expect(await store.makeLink(org: "acme", seat: "finance", email: "carol@example.com") == .refused("作成できませんでした。"))
        #expect(members.reads == 0)
        source.set(link: .failure(NodeError.unreadable("cut off")))
        #expect(await store.makeLink(org: "acme", seat: "finance", email: "carol@example.com") == .notKnown)
        #expect(source.asked.last == "list" && members.reads == 1)
    }
}
