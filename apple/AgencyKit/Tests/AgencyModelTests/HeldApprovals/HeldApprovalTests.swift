@testable import AgencyAPI
@testable import AgencyModel
@testable import AgencyProtocol
import Foundation
import Testing

/// This app's key, said to be kept in hardware or in a file, and what it was asked to sign.
private final class Signer: DeviceSigner, @unchecked Sendable {
    static let key = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    private let lock = NSLock()
    private var _reasons: [String] = []
    private let word: Custody
    var failure: (any Error)?
    init(_ word: Custody = .hardware) { self.word = word }
    var publicKey: DevicePublicKey { Self.key.publicKey }
    var custody: DeviceKeyCustody { .claiming(word, of: publicKey) }
    var reasons: [String] { lock.withLock { _reasons } }
    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { _reasons.append(reason) }
        if let failure { throw failure }
        return try await Self.key.sign(text, reason: reason)
    }
}

private func heldTerms(id: String = "h-1", org: String = "acme", custody: String = "browser", root: String = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=", change: String = #""kind":"clearTarget","unit":"app","kpi":"activation""#) -> HeldApprovalTerms {
    let text = #"{"org":"\#(org)","root":"\#(root)","account":"alice","after":2,"afterDigest":"3fd9a0763d89edfa9ac815d197c32956149d5aac51f2717a39be61970027e6db","custody":"\#(custody)","change":{"id":"\#(id)","org":"\#(org)","member":"alice",\#(change),"what":"w","receivedAt":"2026-12-17T12:00:00Z"}}"#
    return try! JSONDecoder().decode(HeldApprovalTerms.self, from: Data(text.utf8))
}

private final class Poster: HeldApprovalPoster, @unchecked Sendable {
    private let lock = NSLock()
    private var _sent: [SignedHeldApproval] = []
    private let answered: HeldApprovalTerms
    private var custodies: [String?]
    private var isClockRead = false
    /// - Parameter custodies: what the org lists this app's key with, read by read (the last one stays); `nil` for an org that does not list it.
    init(_ answered: HeldApprovalTerms = heldTerms(), custodies: [String?] = ["hardware"]) { (self.answered, self.custodies) = (answered, custodies) }
    var sent: [SignedHeldApproval] { lock.withLock { _sent } }
    func heldApprovalTerms(org: String, id: String) async throws -> HeldApprovalTerms { answered }
    func approveHeld(_ approval: SignedHeldApproval) async throws -> HeldApproved {
        lock.withLock { _sent.append(approval) }
        return HeldApproved(org: approval.approval.org, version: approval.approval.after + 1)
    }
    func devices() async throws -> DeviceList {
        let custody = lock.withLock { custodies.count > 1 ? custodies.removeFirst() : custodies[0] }
        let own = custody.map { #"{"addedAt":"2026-11-24T12:00:00Z","id":"my-phone","label":"Phone","publicKey":"\#(Signer.key.publicKey.string)","custody":"\#($0)"}"# }
        return try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(own ?? "")]}],"requests":[]}"#.utf8))
    }
    func refreshSession() async throws -> Session {
        lock.withLock { isClockRead = true }
        return try JSONDecoder().decode(Session.self, from: Data(#"{"writeToken":"w","now":"2026-12-17T12:00:00Z"}"#.utf8))
    }
    /// An hour behind until the session is read again, as a phone whose clock is off.
    func nodeNow() async -> Date { Timestamp.date(from: lock.withLock { isClockRead } ? "2026-12-17T12:00:00Z" : "2026-12-17T11:00:00Z")! }
}

@Suite("Held approval sender")
struct HeldApprovalSenderTests {
    @Test("the change of the vectors is digested as the node digests it")
    func vectorDigest() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let all = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("testdata/vectors.json"))) as? [String: Any])
        let vector = try #require(all["heldApproval"] as? [String: Any])
        let held = try JSONDecoder().decode(HeldChange.self, from: JSONSerialization.data(withJSONObject: try #require(vector["held"])))
        #expect(try HeldApproval.changeDigest(of: held.json) == (vector["change"] as? [String: Any])?["digest"] as? String)
    }

    @Test("it signs exactly the change of the terms, as this device's id in the org, for ten minutes of the node's clock, after one Face ID that names the change")
    func signs() async throws {
        let (poster, signer) = (Poster(), Signer())
        let sender = HeldApprovalSender(poster: poster, signer: signer, randomBytes: { [UInt8](repeating: 0xab, count: 16) })
        let shown = try await sender.terms(org: "acme", id: "h-1")
        #expect(signer.reasons.isEmpty && poster.sent.isEmpty, "reading signs nothing")
        #expect(try await sender.approve(shown) == HeldApproved(org: "acme", version: 3))
        let sent = try #require(poster.sent.first)
        #expect(sent.approval == HeldApproval(
            org: "acme", root: shown.root, account: "alice", device: "my-phone", handle: "h-1", change: try HeldApproval.changeDigest(of: shown.change.json), after: 2,
            afterDigest: shown.afterDigest, once: String(repeating: "ab", count: 16), at: "2026-12-17T12:00:00Z", ends: "2026-12-17T12:10:00Z"
        ))
        #expect(Signer.key.publicKey.verifies(try #require(Data(base64Encoded: sent.signature)), over: try signedText(kind: .heldApproval, body: sent.approval.json)))
        #expect(signer.reasons == ["組織の変更を承認する: 目標を外す"])
    }

    @Test("terms whose root key is no key are refused before Face ID")
    func malformed() async {
        let (poster, signer) = (Poster(), Signer())
        await #expect(throws: HeldApprovalError.malformedKey) { _ = try await HeldApprovalSender(poster: poster, signer: signer).approve(heldTerms(root: "AAAA")) }
        #expect(signer.reasons.isEmpty && poster.sent.isEmpty)
    }

    @Test("each approval has a one-time id of its own")
    func onces() async throws {
        let poster = Poster()
        let sender = HeldApprovalSender(poster: poster, signer: Signer())
        for _ in 0..<2 { _ = try await sender.approve(heldTerms()) }
        #expect(Set(poster.sent.map(\.approval.once)).count == 2)
    }

    @Test("another change than the one asked for is not shown", arguments: [heldTerms(id: "h-2"), heldTerms(org: "other")])
    func another(answered: HeldApprovalTerms) async {
        let sender = HeldApprovalSender(poster: Poster(answered), signer: Signer())
        await #expect(throws: HeldApprovalSenderError.anotherChange) { _ = try await sender.terms(org: "acme", id: "h-1") }
    }

    @Test("a device the org does not list, or lists with a custody below the terms', is refused before the terms are shown")
    func refusedBefore() async {
        let absent = HeldApprovalSender(poster: Poster(custodies: [nil]), signer: Signer())
        await #expect(throws: DeviceDecisionError.notAdded(org: "acme")) { _ = try await absent.terms(org: "acme", id: "h-1") }
        for (needed, listed) in [("hardware", "browser"), ("browser", "file"), ("file", "file")] {
            let sender = HeldApprovalSender(poster: Poster(heldTerms(custody: needed), custodies: [listed]), signer: Signer())
            await #expect(throws: HeldApprovalSenderError.needsHardware) { _ = try await sender.terms(org: "acme", id: "h-1") }
        }
    }

    @Test("the list of devices is read again before the signature: one removed or lowered meanwhile signs nothing")
    func refusedAgain() async throws {
        for later in [nil, "file"] as [String?] {
            let (poster, signer) = (Poster(custodies: ["hardware", later]), Signer())
            let sender = HeldApprovalSender(poster: poster, signer: signer)
            let shown = try await sender.terms(org: "acme", id: "h-1")
            await #expect(throws: (any Error).self) { _ = try await sender.approve(shown) }
            #expect(signer.reasons.isEmpty && poster.sent.isEmpty)
        }
    }
}

@Suite("Which held changes a device approves")
struct HeldApprovalRulesTests {
    private func least(_ kind: String?, custody: [String]? = nil) -> Custody? {
        HeldApprovalRules.leastCustody(for: RootChangeRef(id: "h", org: "acme", receivedAt: "t", kind: kind, custody: custody))
    }

    @Test("the node's table: a key put in the org or browsers let write needs hardware, the rest a browser, and no device approves any other kind")
    func table() {
        for kind in ["addMember", "claimSeat", "addDevice"] { #expect(least(kind) == .hardware) }
        for kind in ["removeDevice", "renameDevice", "setAim", "clearAim", "setTarget", "clearTarget", "setUnitBudget", "clearUnitBudget"] { #expect(least(kind) == .browser) }
        #expect(least("setTalkCustody", custody: ["hardware", "browser"]) == .hardware && least("setTalkCustody") == .hardware && least("setTalkCustody", custody: ["hardware"]) == .browser)
        for kind in ["unitChange", "addKpi", "later", nil] { #expect(least(kind) == nil) }
    }

    @Test("a key in a file never approves, nor one of a custody that is not known; hardware approves all")
    func ranks() {
        for needed in [Custody.hardware, .browser, .file] {
            #expect(HeldApprovalRules.canApprove(with: .hardware, needing: needed))
            for own in [Custody.file, .unknown, nil] { #expect(!HeldApprovalRules.canApprove(with: own, needing: needed)) }
        }
        #expect(HeldApprovalRules.canApprove(with: .browser, needing: .browser) && !HeldApprovalRules.canApprove(with: .browser, needing: .hardware))
        #expect(!HeldApprovalRules.canApprove(with: .hardware, needing: .unknown))
    }

    @Test("a change says what it needs when the node says it takes approvals, in the account or by the capability, and never to a member it hosts")
    func offeredByTheNode() {
        func item(_ extra: String, listed: Bool = false) -> RootChangeNotice.Item? {
            let text = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[]\#(extra),"rootChanges":[{"id":"h","org":"acme","receivedAt":"t","kind":"addMember","member":"carol","label":"Carol"}]}"#
            return RootChangeNotice(me: try! JSONDecoder().decode(Me.self, from: Data(text.utf8)), listsHeldApprovals: listed)?.items.first
        }
        #expect(item(#","rootApprovals":[]"#)?.leastCustody == .hardware && item("")?.leastCustody == nil)
        #expect(item("", listed: true)?.leastCustody == .hardware)
        let guest = #","guest":{"member":"erin","org":"acme"}"#
        #expect(item(guest, listed: true)?.leastCustody == nil && item(guest + #","rootApprovals":[]"#)?.leastCustody == nil)
    }
}

/// An approver whose answers the test gives, and which can hold one back.
private final class Script: HeldApprover, @unchecked Sendable {
    private let lock = NSLock()
    private var gate: CheckedContinuation<Void, Never>?
    private var _approved: [HeldApprovalTerms] = []
    let ownCustody: Custody?
    var holds = false
    var reads: Result<HeldApprovalTerms, any Error> = .success(heldTerms())
    var answers: Result<HeldApproved, any Error> = .success(HeldApproved(org: "acme", version: 3))
    init(_ custody: Custody? = .hardware) { ownCustody = custody }
    var approved: [HeldApprovalTerms] { lock.withLock { _approved } }
    var isHolding: Bool { lock.withLock { gate != nil } }
    func release() { lock.withLock { let waiting = gate; gate = nil; return waiting }?.resume() }
    private func wait() async { if holds { await withCheckedContinuation { one in lock.withLock { gate = one } } } }
    func terms(org: String, id: String) async throws -> HeldApprovalTerms { await wait(); return try reads.get() }
    func approve(_ terms: HeldApprovalTerms) async throws -> HeldApproved {
        lock.withLock { _approved.append(terms) }
        await wait()
        return try answers.get()
    }
}

@MainActor
@Suite("Held approval store")
struct HeldApprovalStoreTests {
    @MainActor private final class Count { var value = 0 }
    private let item = RootChangeNotice.Item(id: "h-1", what: "w", org: "Acme", orgID: "acme", receivedAt: nil, leastCustody: .browser)

    @Test("the terms are shown first; only the confirmation approves them, exactly as shown, and the inbox is read again")
    func approves() async {
        let (script, reread) = (Script(), Count())
        let store = HeldApprovalStore(approver: script) { reread.value += 1 }
        await store.confirm()
        #expect(store.opened == nil && script.approved.isEmpty, "nothing is approved that was not shown")
        await store.open(item)
        #expect(store.opened?.step == .confirm(heldTerms()) && script.approved.isEmpty && reread.value == 0)
        await store.confirm()
        #expect(store.opened?.step == .signed(HeldApproved(org: "acme", version: 3)) && script.approved == [heldTerms()] && reread.value == 1)
        store.close()
        #expect(store.opened == nil)
    }

    @Test("a change no device approves, or that this device's key is not kept well enough for, is not offered and does not open")
    func notOffered() async {
        let notApprovable = RootChangeNotice.Item(id: "h-1", what: "w", org: "Acme", orgID: "acme", receivedAt: nil)
        for (store, item) in [(HeldApprovalStore(approver: Script()), notApprovable), (HeldApprovalStore(approver: Script(.file)), item), (HeldApprovalStore(approver: Script(nil)), item)] {
            #expect(!store.offers(item))
            await store.open(item)
            #expect(store.opened == nil)
        }
        #expect(HeldApprovalStore(approver: Script()).offers(item))
    }

    @Test("a cancelled confirmation leaves the sheet as it was, says nothing and reads nothing again")
    func cancelled() async {
        let (script, reread) = (Script(), Count())
        script.answers = .failure(SigningFailure.cancelled)
        let store = HeldApprovalStore(approver: script) { reread.value += 1 }
        await store.open(item)
        await store.confirm()
        #expect(store.opened?.step == .confirm(heldTerms()) && reread.value == 0)
    }

    @Test("a refusal is said in the app's words, the inbox is read again since the answer may be what was lost, and trying again reads the terms again")
    func failures() async {
        let (script, reread) = (Script(), Count())
        let store = HeldApprovalStore(approver: script) { reread.value += 1 }
        let said: [(any Error, String)] = [
            (NodeError.http(status: 401, message: "x"), Ja.HeldApproval.notHeld), (NodeError.http(status: 409, message: "spent"), Ja.Failure.Write.refused("spent")),
            (URLError(.timedOut), Ja.Failure.Write.unreachable), (HeldApprovalSenderError.needsHardware, Ja.HeldApproval.needsHardware),
        ]
        for (error, words) in said {
            script.answers = .failure(error)
            await store.open(item)
            await store.confirm()
            #expect(store.opened?.step == .failed(words))
        }
        #expect(reread.value == said.count)
        script.reads = .failure(NodeError.http(status: 404, message: nil))
        await store.open(item)
        #expect(store.opened?.step == .failed(Ja.Failure.Write.gone))
    }

    @Test("terms that come after the sheet was closed open nothing")
    func closedWhileReading() async {
        let script = Script()
        script.holds = true
        let store = HeldApprovalStore(approver: script)
        let reading = Task { await store.open(item) }
        await waitUntil { script.isHolding }
        #expect(store.opened?.step == .reading)
        store.close()
        script.release()
        await reading.value
        #expect(store.opened == nil)
    }

    @Test("while an approval is on its way the sheet stays, no other opens, and it is not sent twice")
    func sending() async {
        let script = Script()
        let store = HeldApprovalStore(approver: script)
        await store.open(item)
        script.holds = true
        let sending = Task { await store.confirm() }
        await waitUntil { script.isHolding }
        #expect(store.isSending)
        store.close()
        await store.open(item)
        await store.confirm()
        #expect(store.opened?.step == .sending(heldTerms()) && script.approved.count == 1)
        script.release()
        await sending.value
        #expect(store.opened?.step == .signed(HeldApproved(org: "acme", version: 3)))
    }
}

@Suite("The lines of the approval sheet")
struct HeldApprovalLineTests {
    @Test("every field the approval binds has a line, made printable, with the org and the kind first")
    func lines() {
        let held = heldTerms(change: #""kind":"addDevice","label":"Pho\u202ene","device":"d-1","key":"p256:AAAA","keyCustody":"hardware""#)
        #expect(HeldApprovalLine.all(of: held, org: "Acme") == [
            .init(name: "組織", value: "Acme（acme）"), .init(name: "変更", value: "ブラウザやアプリの追加"), .init(name: "メンバー", value: "alice"), .init(name: "名前", value: "Pho?ne"),
            .init(name: "ブラウザやアプリ", value: "d-1"), .init(name: "鍵", value: "p256:AAAA"), .init(name: "鍵の保管場所", value: "ハードウェア"),
        ])
        let talk = heldTerms(change: #""kind":"setTalkCustody","team":"app","custody":["hardware","browser"]"#)
        #expect(HeldApprovalLine.all(of: talk, org: "acme").map(\.value) == ["acme", "チームのエージェントに書けるブラウザやアプリ", "alice", "app", "ハードウェア、ブラウザ"])
        let budget = heldTerms(change: #""kind":"setUnitBudget","unit":"dev","weeklyBudgetUsd":140"#)
        #expect(HeldApprovalLine.all(of: budget, org: "acme").last == .init(name: "週次予算（米ドル）", value: "140"))
    }

    @Test("each field has a name of its own, so that no line hides another")
    func names() {
        let names = HeldChange.Field.allCases.map(Ja.HeldApproval.name(of:)) + [Ja.HeldApproval.org, Ja.HeldApproval.kind]
        #expect(Set(names).count == names.count)
    }
}
