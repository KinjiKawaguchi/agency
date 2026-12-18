#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI
import Testing
@testable import AgencyUI

/// The desk drawn at phone width. Each test checks the one rule the owner asked for (nothing is wider
/// than the screen) and, when `AGENCY_SNAPSHOT_DIR` is set, leaves a PNG to look at.
@MainActor
@Suite("Desk renderings", .serialized)
struct DeskSnapshotTests {
    private let now = UIFixtures.now
    private let width = Snapshot.phoneWidth

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)", sourceLocation: sourceLocation)
        #expect(result.size.height > 40, sourceLocation: sourceLocation)
    }

    // MARK: The pile

    private var pileTeam: Team {
        UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-long", kind: "proposal", title: UIFixtures.longJapaneseTitle, blocks: ["backend", "lead"],
                options: [UIFixtures.option("approve", "承認する"), UIFixtures.option("reject", "却下する")]
            ),
            UIFixtures.request(id: "r-unbroken", title: "Merge \(UIFixtures.unbrokenID) into main?", from: UIFixtures.unbrokenID),
            UIFixtures.request(id: "r-others", title: "Should the nightly export include archived projects?", to: "frontend"),
        ], mine: [Teams.q, Teams.p, Teams.d, "r-long", "r-unbroken"])
    }

    @Test("the pile, with a very long title and an id with no spaces, fits the screen in light and dark")
    func pile() {
        let team = pileTeam
        let items = Desk.openItems([team])
        let view = InboxPile(items: items, situation: Situation(teams: [team], items: items), now: now, isStatic: true)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("desk-pile", view, scheme: scheme), "the pile (\(scheme))")
        }
    }

    @Test("a group folded shows its heading and its count and none of its cards, and a kind chosen that holds nothing says so")
    func foldedAndNarrowed() {
        let team = pileTeam
        let items = Desk.openItems([team])
        var folds = InboxFolds()
        folds.toggle(.group(InboxKind.decision.rawValue))
        let folded = InboxPile(items: items, situation: Situation(teams: [team], items: items), now: now, folds: folds, isStatic: true)
        expectFits(Snapshot.capture("desk-folded", folded), "the pile with a group folded")
        let narrowed = InboxPile(items: items, situation: Situation(teams: [team], items: items), now: now, filter: .group(InboxKind.sign.rawValue), isStatic: true)
        expectFits(Snapshot.capture("desk-narrowed", narrowed), "a kind with nothing in it")
    }

    @Test("searching marks the words and says where a post holds them, filtering shows its chips, and no match says so with the way back")
    func searching() {
        let team = UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-thread", kind: "proposal", title: "Choose the export format",
                thread: [["from": "owner", "text": "Does the nightly database dump need the archived projects too, or only the live ones?", "at": "2026-11-24T13:00:00Z"]]
            ),
        ])
        let items = Desk.openItems([team])
        let situation = Situation(teams: [team], items: items)
        let searched = InboxPile(items: items, situation: situation, now: now, query: InboxQuery(text: "database"), isStatic: true)
        expectFits(Snapshot.capture("desk-search", searched), "a search with a hit in a post")
        let query = InboxQuery(text: "export", places: [InboxPlace(org: "acme", team: "app")], drafters: ["Lead"])
        let filtering = InboxPile(items: items, situation: situation, now: now, query: query, isFilterOpen: true, isStatic: true)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("desk-filters", filtering, scheme: scheme), "the filters open (\(scheme))")
        }
        let none = InboxPile(items: items, situation: situation, now: now, query: InboxQuery(text: "nothing like this"), isStatic: true)
        expectFits(Snapshot.capture("desk-no-match", none), "a search with no match")
    }

    @Test("a request with posts says how many, and one with a reply the owner has not seen has a dot and says so")
    func newReplies() {
        let team = UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-replies", kind: "proposal", title: "Choose the export format",
                thread: [
                    ["from": "owner", "text": "What about CSV?", "at": "2026-11-24T13:00:00Z"],
                    ["from": "lead", "text": "CSV is fine.", "at": "2026-11-24T14:00:00Z"],
                    ["from": "backend", "text": "JSON is easier for us.", "at": "2026-11-24T15:00:00Z"],
                ]
            ),
        ])
        let items = Desk.openItems([team])
        let view = InboxPile(items: items, situation: Situation(teams: [team], items: items), now: now, unread: { $0.request.id == "r-replies" ? 2 : 0 }, isStatic: true)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("desk-new-replies", view, scheme: scheme), "a request with new replies (\(scheme))")
        }
    }

    @Test("a long exchange shows its newest posts under the box to decide, folds the rest, and shows them all when asked")
    func longExchange() {
        let thread: [[String: Any]] = (0..<14).map { index in
            [
                "from": index.isMultiple(of: 2) ? "owner" : "lead",
                "text": index.isMultiple(of: 2) ? "Question \(index): what happens to the archived projects if we choose the long option?" : "Answer \(index): they stay where they are, and the export only reads them.",
                "at": String(format: "2026-11-24T12:%02d:00Z", 10 + index * 3),
            ]
        }
        let team = UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-long-exchange", kind: "proposal", title: "Choose the export format", context: "The nightly export can be CSV or JSON.",
                blocks: ["backend", "frontend"], options: [UIFixtures.option("csv", "CSV", recommended: true, detail: "Opens in a spreadsheet."), UIFixtures.option("json", "JSON")],
                thread: thread
            ),
        ])
        let item = UIFixtures.item("r-long-exchange", in: team)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("detail-long-exchange", detail(item, draft: DeskDraft(text: "Let us go with CSV.", optionKey: "csv")), scheme: scheme), "a long exchange (\(scheme))")
        }
        expectFits(Snapshot.capture("detail-long-exchange-open", detail(item, startsExpanded: true)), "a long exchange with every post")
    }

    @Test("the bar at the bottom says what it opens, before and after an option is picked, and the sheet holds the box to decide")
    func bar() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.p, in: team)
        let option = item.request.options[0]
        for scheme in [ColorScheme.light, .dark] {
            let open = DecideBarView(bar: DecideBar(item: item, draft: DeskDraft()), onOpen: {})
            let ready = DecideBarView(bar: DecideBar(item: item, draft: DeskDraft(optionKey: option.key)), onOpen: {})
            let view = VStack(spacing: 24) { open; ready }
            expectFits(Snapshot.capture("decide-bar", view, scheme: scheme), "the bar (\(scheme))")
        }
        let box = DecideBox(
            item: item, draft: DeskDraft(text: "With one condition.", optionKey: option.key), status: .idle, isStatic: true,
            onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
        )
        expectFits(Snapshot.capture("decide-sheet", box), "the box in the sheet")
    }

    @Test("the confirmation before a decision shows what is about to be sent, with the checkbox and the two buttons")
    func confirm() {
        let item = UIFixtures.item(Teams.p, in: UIFixtures.team())
        let option = item.request.options[0]
        for scheme in [ColorScheme.light, .dark] {
            let chosen = ConfirmSheet(summary: ConfirmationSummary(item: item, reply: .choose(optionKey: option.key, note: "With one condition.")), skipsNext: .constant(false), onSend: {}, onCancel: {})
            expectFits(Snapshot.capture("confirm", chosen, scheme: scheme), "the confirmation (\(scheme))")
        }
        // The words follow the device's own confirmation: a key that takes the passcode says so, and a Mac's says its password.
        let passcode = ConfirmSheet(summary: ConfirmationSummary(item: item, reply: .choose(optionKey: option.key, note: "With one condition.")), skipsNext: .constant(false), onSend: {}, onCancel: {})
        expectFits(Snapshot.capture("confirm-passcode", passcode.environment(\.keyProtection, .faceIDOrPasscode)), "the confirmation of a key that takes the passcode")
        expectFits(Snapshot.capture("confirm-mac", passcode.environment(\.keyProtection, .touchIDOrPassword)), "the confirmation of a Mac's key")
        let comment = ConfirmSheet(summary: ConfirmationSummary(item: item, reply: .comment("A question first.")), skipsNext: .constant(true), onSend: {}, onCancel: {})
        expectFits(Snapshot.capture("confirm-comment", comment), "the confirmation of a comment")
    }

    @Test("a replaced explanation is said in a notice (a rule at its left) above the box, whose buttons that send wait")
    func replacedExplanation() {
        let item = UIFixtures.item(Teams.p, in: UIFixtures.team())
        let option = item.request.options[0]
        for scheme in [ColorScheme.light, .dark] {
            let view = RequestDetail(
                item: item, draft: DeskDraft(text: "With one condition.", optionKey: option.key), status: .idle, now: now, isStatic: true,
                isExplanationChanged: true, onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
            )
            expectFits(Snapshot.capture("explanation-replaced", view, scheme: scheme), "a replaced explanation (\(scheme))")
        }
    }

    @Test("the inbox before the node has answered keeps its words and draws bars where the values go")
    func loading() {
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("desk-loading", InboxSkeleton(), scheme: scheme), "the loading inbox (\(scheme))")
        }
    }

    @Test("the loading inbox holds the place of the filter band: the cards start as far down as in the loaded list")
    func loadingHoldsTheBand() {
        for scheme in [ColorScheme.light, .dark] {
            let with = Snapshot.capture("desk-loading-band", InboxSkeleton(), scheme: scheme)
            let without = Snapshot.capture("desk-loading-no-band", InboxSkeleton(holdsFilterBand: false), scheme: scheme)
            let band = Snapshot.capture("desk-band", InboxFilterBand(query: .constant(InboxQuery()), line: "", isFilterOpen: .constant(false), isStatic: true), scheme: scheme)
            let band16 = band.size.height - 32
            #expect(abs((with.size.height - without.size.height) - (band16 + Theme.spacing)) < 0.5, "the skeleton is the band and one gap taller (\(scheme))")
        }
    }

    @Test("an empty desk says there is nothing to decide")
    func emptyPile() {
        let team = UIFixtures.team(extra: [], replacing: true)
        let view = InboxPile(items: [], situation: Situation(teams: [team], items: []), now: now, isStatic: true)
        expectFits(Snapshot.capture("desk-empty", view), "the empty desk")
    }

    // MARK: A request open

    private func detail(
        _ item: DeskItem, draft: DeskDraft = DeskDraft(), status: ReplyStatus = .idle, startsExpanded: Bool = false
    ) -> RequestDetail {
        RequestDetail(item: item, draft: draft, status: status, now: now, isStatic: true, startsExpanded: startsExpanded, onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {})
    }

    @Test("a question with options: none picked, one picked with a note")
    func questionWithOptions() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.q, in: team)
        expectFits(Snapshot.capture("detail-options", detail(item)), "a question with options")
        let picked = detail(item, draft: DeskDraft(text: "インデックスを付けてからお願いします。", optionKey: "b"))
        expectFits(Snapshot.capture("detail-options-picked", picked), "a question with an option picked")
    }

    @Test("a proposal with a document, in light and dark")
    func proposal() {
        let team = UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-doc", kind: "proposal", title: "クラウド移行計画の承認", context: "来期の基盤について、三段階で移す案です。",
                document: UIFixtures.document, blocks: ["backend"],
                options: [
                    UIFixtures.option("approve", "承認する", recommended: true, detail: "費用は据え置き。切り戻し手順あり。"),
                    UIFixtures.option("reject", "却下する"),
                ],
                thread: [["from": "lead", "text": "前回は予算の件で差し戻しました。", "at": "2026-11-23T09:00:00Z"]]
            ),
        ])
        let item = UIFixtures.item("r-doc", in: team)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("detail-proposal", detail(item, draft: DeskDraft(optionKey: "approve")), scheme: scheme), "the proposal (\(scheme))")
        }
    }

    @Test("the comment path: text typed, no option picked, the comment button and what it means")
    func commentPath() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.q, in: team)
        let view = detail(item, draft: DeskDraft(text: "決める前に、移行にかかる時間を教えてください。"))
        expectFits(Snapshot.capture("detail-comment", view), "the comment path")
    }

    @Test("a very long title and long unbroken text wrap and never widen the screen")
    func longTitle() {
        let team = UIFixtures.team(extra: [
            UIFixtures.request(
                id: "r-long", kind: "proposal", title: UIFixtures.longJapaneseTitle + UIFixtures.unbrokenID,
                context: "Branch \(UIFixtures.unbrokenID) waits on \(UIFixtures.unbrokenID)",
                blocks: ["backend"], options: [UIFixtures.option("go", "承認 " + UIFixtures.unbrokenID, detail: UIFixtures.unbrokenID)]
            ),
        ])
        let item = UIFixtures.item("r-long", in: team)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("detail-long", detail(item, draft: DeskDraft(text: UIFixtures.unbrokenID, optionKey: "go")), scheme: scheme), "the long title (\(scheme))")
        }
    }

    @Test("a request for someone else can be read and not answered")
    func notMine() {
        let team = UIFixtures.team(extra: [UIFixtures.request(id: "r-other", title: "Should the export include archives?", to: "frontend", options: [UIFixtures.option("y", "Yes")])], mine: [])
        let item = UIFixtures.item("r-other", in: team)
        expectFits(Snapshot.capture("detail-not-mine", detail(item)), "a request for someone else")
    }

    @Test("a decision that is open with no options is answered in words")
    func answerInWords() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.d, in: team)
        expectFits(Snapshot.capture("detail-answer", detail(item, draft: DeskDraft(text: "旧形式の書き出しは来月で終了します。"))), "an answer in words")
    }

    @Test("signing and failed")
    func statuses() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.q, in: team)
        let draft = DeskDraft(text: "後で連絡します。")
        expectFits(Snapshot.capture("detail-sending", detail(item, draft: draft, status: .sending)), "sending")
        expectFits(Snapshot.capture("detail-failed", detail(item, draft: draft, status: .failed("writes are for the owner"))), "failed")
    }

    // MARK: Adding this phone

    @Test("the pairing card in each state: not asked yet, waiting with the code, failed")
    func pairing() {
        func card(_ status: PairingStore.Status, asking: Bool = false) -> PairingCard {
            PairingCard(status: status, isAsking: asking, onAdd: {}, onCheck: {})
        }
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("pairing-not-requested", card(.notRequested), scheme: scheme), "not requested (\(scheme))")
            expectFits(Snapshot.capture("pairing-waiting", card(.waiting(code: "a652-124a-fda7", approval: .fromDevices(labels: ["MacBook", "iPad"]))), scheme: scheme), "waiting (\(scheme))")
            expectFits(Snapshot.capture("pairing-waiting-node", card(.waiting(code: "a652-124a-fda7", approval: .atTheNode(command: "agency device-add --dir /srv/agency"))), scheme: scheme), "waiting at the node (\(scheme))")
        }
        expectFits(Snapshot.capture("pairing-asking", card(.notRequested, asking: true)), "asking")
        expectFits(Snapshot.capture("pairing-failed", card(.failed("HTTP 502"))), "failed")
    }

    @Test("a request opened on a phone that is not added yet can be read, and says so")
    func detailBeforePairing() {
        let team = UIFixtures.team()
        let item = UIFixtures.item(Teams.q, in: team)
        let view = RequestDetail(
            item: item, draft: DeskDraft(text: "待ってください", optionKey: "a"), status: .idle, now: now, isDeviceReady: false, isStatic: true,
            onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
        )
        expectFits(Snapshot.capture("detail-not-added", view), "a request before the phone is added")
    }

    // MARK: What was decided lately

    @Test("what was decided lately: a decision made, one that did not get through (kept, refused for good, and refused by the node), with the long ones")
    func decided() {
        let log = UIFixtures.decisionLog("decision-log-member").entries + UIFixtures.decisionLog("decision-log").entries
        var retry = pending(2)
        retry.failedForTest(.init(reason: "HTTP 503", isFinal: false))
        var refused = pending(3, title: UIFixtures.longJapaneseTitle)
        refused.failedForTest(.init(reason: "refused: " + UIFixtures.unbrokenID, isFinal: true))
        let rows = DecidedRows.rows(pending: [pending(1), retry, refused], recent: log)
        let view = DecidedRowsView(rows: rows, failure: nil, now: now, onSendAgain: { _ in }, onDiscard: { _ in })
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("decided", view, scheme: scheme), "what was decided lately (\(scheme))")
        }
    }

    private func pending(_ number: Int, title: String = "Pay the invoice?") -> PendingDecision {
        let envelope = DecisionEnvelope(id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "r-\(number)", text: "ok", choice: "a", account: "alice", at: "2026-11-27T10:00:00Z")
        return PendingDecision(
            itemID: "acme:app:r-\(number)", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: title, choiceLabel: "Approve"),
            isComment: false, createdAt: now.addingTimeInterval(-Double(number) * 60)
        )
    }
}

/// The ids of the shared sample's three requests.
enum Teams {
    static let q = "r-20261124-110000-a1b2"
    static let p = "r-20261124-113000-c3d4"
    static let d = "app#14"
}
#endif
