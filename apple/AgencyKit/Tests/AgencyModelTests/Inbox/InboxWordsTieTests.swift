@testable import AgencyModel
import Foundation
import Testing

/// The inbox's words are the web's, letter for letter: each is read from `web/src/i18n/ja/inbox.ts`, so that a change on either side fails here, and a word the web adds
/// fails here until it is compared or named as not in the app yet.
@Suite("The inbox's words are the web's")
struct InboxWordsTieTests {
    /// The web's key, and the app's word for it.
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Inbox
        typealias I = Ja.InboxItem
        return [
            ("title", [], W.title),
            ("search", [], W.searchPlaceholder),
            ("filter", [], W.filterButton),
            ("kindsLabel", [], W.kindsLabel),
            ("kinds.all", [], W.filterAll),
            ("kinds.decision", [], W.heading(.decision)),
            ("kinds.question", [], W.heading(.question)),
            ("kinds.sign", [], W.heading(.sign)),
            ("others", [], W.others),
            ("filters.places", [], W.placesLabel),
            ("filters.orgAll", ["acme"], W.wholeOrg("acme")),
            ("filters.froms", [], W.draftersLabel),
            ("applied.label", [], W.conditionsLabel),
            ("applied.query", ["plan"], W.quoted("plan")),
            ("applied.drop", ["acme"], W.drop("acme")),
            ("applied.clear", [], W.clearAll),
            ("applied.results", ["2", "5"], W.matches(2, of: 5)),
            ("applied.matching", ["2"], W.matching(2)),
            ("applied.none", [], W.noMatches),
            ("card.from", ["Lead"], W.from("Lead")),
            ("card.waiting", ["2"], W.membersWaiting(2)),
            ("card.newReplies", ["3"], W.newReplies(3)),
            ("card.signOnRoot", [], W.signAt),
            ("card.othersLine", ["Frontend"], W.othersWaiting("Frontend")),
            ("card.othersLineUnnamed", [], W.othersWaitingUnnamed),
            ("loading", [], W.loading),
            ("empty.title", [], W.emptyTitle),
            ("empty.text", [], W.emptyText),
            ("noMatch.title", [], W.noMatchTitle),
            ("noMatch.text", [], W.noMatchText),
            ("noMatch.clear", [], W.clearConditions),
            ("failed.retry", [], W.readAgain),
            ("decided.title", [], W.recent),
            // The open request, the box to decide, the bar, the posts, the confirmation, what was decided, the explanation and the settings' row.
            ("detail.from", ["Lead", "4 時間前"], I.from("Lead", when: "4 時間前")), ("detail.blocked", ["3"], I.blocked(3)), ("detail.nothingOpen", [], I.nothingOpen),
            ("box.options", [], I.options), ("box.recommended", [], I.recommended), ("box.replyLabel", [], I.replyLabel), ("box.commentLabel", ["Lead"], I.commentLabel(from: "Lead")),
            ("box.decide", [], I.decide), ("box.reply", [], I.reply), ("box.decideWith", ["Yes"], I.decideWith("Yes")), ("box.replyWith", ["Yes"], I.replyWith("Yes")),
            ("box.comment", [], I.comment), ("box.needOption", [], I.needOption),
            ("box.overLimit", ["4,000", "1,204"], I.commentOverLimit(1204)),
            ("bar.label", [], I.barLabel), ("bar.decideOrComment", [], I.decideOrComment), ("bar.comment", [], I.barComment), ("bar.sheet", [], I.sheetTitle), ("bar.close", [], I.close),
            ("thread.label", [], I.threadLabel), ("thread.you", [], I.you), ("thread.jumpToFirst", [], I.jumpToFirst), ("thread.showOlder", ["5"], I.showOlder(5)),
            ("thread.foldOlder", [], I.foldOlder),
            ("confirm.label", [], I.confirmLabel), ("confirm.title", [], I.confirmTitle), ("confirm.commentOnly", [], I.commentOnly), ("confirm.chose", ["Yes"], I.chose("Yes")),
            ("confirm.note", ["Thanks"], I.note("Thanks")), ("confirm.skip", [], I.confirmSkip), ("confirm.send", [], I.confirmSend), ("confirm.cancel", [], I.confirmCancel),
            ("decided.failed", [], I.decidedFailed), ("decided.resend", [], I.resend), ("decided.discard", [], I.discard),
            ("decided.refusedLead", [], I.decidedRefused), ("decided.discardNote", [], I.discardNote), ("decided.signInEnded", [], I.decidedSignInEnded), ("decided.expired", [], I.decidedExpired),
            // A decision being tried again says when the next try is, in the words of a message kept on the device (the same sentence in the Talk outbox).
            ("decided.retryingAt", ["5 分後"], Ja.Talk.Kept.retrying(nextInSeconds: 300)), ("decided.retryingNow", [], Ja.Talk.Kept.retrying(nextInSeconds: 0)),
            ("explanation.background", [], I.explanationBackground), ("explanation.about", [], I.explanationAbout), ("explanation.whyNow", [], I.explanationWhyNow),
            ("explanation.ifNobodyDecides", [], I.explanationIfNobodyDecides), ("explanation.terms", [], I.explanationTerms), ("explanation.caution", ["Lead"], I.explanationCaution(author: "Lead")),
            ("explanation.mock", ["Lead"], I.explanationMock(author: "Lead")),
            ("explanation.recommended", [], I.explanationRecommended), ("explanation.effectBetter", [], I.explanationEffectBetter), ("explanation.effectWorse", [], I.explanationEffectWorse),
            ("explanation.done", [], I.explanationDone), ("explanation.todo", [], I.explanationTodo), ("explanation.changed", [], I.explanationChanged), ("explanation.changedRead", [], I.explanationChangedRead),
            ("settings.title", [], I.confirmRow), ("settings.on", [], I.confirmShown), ("settings.off", [], I.confirmHidden), ("settings.label", [], Ja.Settings.confirmSwitch),
            ("settings.onNote", [], Ja.Settings.confirmShown), ("settings.offNote", [], Ja.Settings.confirmHidden), ("settings.hint", [], Ja.Settings.confirmHint),
        ]
    }

    /// What the web says that this app does not say in the inbox's list yet, each in a part of the inbox that comes with its own words: the open request, the box to
    /// decide, the bar, the posts, the confirmation, what was decided, the explanation (and the words of its mock, which the app draws with its own), and the list's sort order, the words of a hit and the web's own failure
    /// title (the app's failure is the desk's banner).
    private static let notInTheListYet: Set<String> = [
        "card.posts", "filters.sort", "filters.sortRecent", "filters.sortWaiting", "filters.withCount", "card.hit", "card.hitFirst", "card.hitDocument", "card.hitOption", "failed.title", "failed.unreachable", "failed.refused", "failed.other",
        "detail.back", "detail.onlyThisTeam", "detail.signHere", "detail.copy", "detail.copied", "box.keys", "decided.failedNote", "thread.writing", "thread.chose", "thread.readDocument",
        "confirm.hint", "decided.commentOnly", "decided.resendFor", "decided.discardFor", "explanation.deltaTo", "explanation.source",
        "explanation.mockDrawing", "explanation.mockNotDrawn", "via.agentKey", "via.revokedAgentKey", "via.agentKeyTitle", "via.revokedAgentKeyTitle",
        // The states of a decision that did not get through that the iPhone does not draw with the web's words yet (#1431): the Android app's stopped row, the seven days (the iPhone sends a decision of any age and the node refuses it, which the row says as a refusal), and the result not confirmed (never on the web or the iPhone).
        "decided.notReached", "decided.expired", "decided.unconfirmed",
    ]

    @Test("each word of the list is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.inbox()
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("a word of a hit starts as the web's does, and the app's own words (a screen reader's, the folds') are the app's alone")
    func hitAndTheApp() throws {
        let web = try WebWords.inbox()
        let start = try #require(web.text("card.hit", "Lead"))
        #expect(Ja.Inbox.hit(who: "Lead", excerpt: "the words").hasPrefix(start))
        #expect(Ja.Inbox.hit(who: "Lead", excerpt: "the words") == "Lead：the words")
        // These have no word on the web: it has no screen reader's value and the web's folds are drawn by the browser.
        #expect(!Ja.Inbox.foldedGroup("質問", count: 2).isEmpty && !Ja.Inbox.openGroup("質問", count: 2).isEmpty)
    }

    @Test("every word of the web's file is either compared here or named as not in the list yet, so a new one is looked at when it is first written")
    func nothingUnseen() throws {
        let web = try WebWords.inbox()
        let seen = Set(Self.pairs().map(\.key)).union(Self.notInTheListYet)
        #expect(Set(web.entries.keys).subtracting(seen).isEmpty, "the web has words that are neither compared nor named: \(Set(web.entries.keys).subtracting(seen).sorted())")
        #expect(seen.subtracting(Set(web.entries.keys)).isEmpty, "named here and gone from the web: \(seen.subtracting(Set(web.entries.keys)).sorted())")
    }

    @Test("the reading of the web's file sees a word that depends on a number as two, steps over code and lists, and reads a typed parameter and a hole with strings in it")
    func readerForms() throws {
        let source = """
        x: T = {
          imported,
          pick: (count, label) => (count === 1 ? `one ${label}` : `${count} labels`),
          code: (state) => {
            if (state) return 'x'
            return 'y'
          },
          pieces: ['a ', ' b'],
          typed: (retry: string | null) => `wait ${retry === null ? 'soon' : `at ${retry}`}`,
          bare: (label: string) => label,
          'quoted-key': 'plain',
          last: 'end',
        }
        """
        let words = try WebWords(source: source)
        #expect(words.text("pick.if", "1", "x") == "one x" && words.text("pick.else", "3", "") == "3 labels" && words.text("pick") == nil)
        #expect(words.text("code") == nil && words.text("pieces") == nil && words.text("imported") == nil)
        #expect(words.text("typed", "7") == "wait ${retry === null ? 'soon' : `at 7`}", "a hole of code is kept as written, with the name filled where it stands")
        #expect(words.text("quoted-key") == "plain" && words.text("last") == "end", "what follows is read")
        #expect(words.text("bare", "Lead") == "Lead", "a word that is only its parameter")
    }

    @Test("the line of a refusal the team's node made later is the desk's own word")
    func teamRefusal() throws {
        let web = try #require(try WebWords.named("desk").text("recent.refusedDetail", "not yours to decide"))
        #expect(Ja.Recent.refusedDetail("not yours to decide") == web)
    }

    @Test("the confirmation's hint is the web's with Face ID where the web says the browser, the one difference of the words")
    func confirmHint() throws {
        let web = try #require(try WebWords.inbox().text("confirm.hint"))
        #expect(Ja.InboxItem.confirmHint == web.replacingOccurrences(of: "このブラウザで署名してから", with: "Face ID で署名してから"))
        #expect(Ja.InboxItem.confirmHint != web)
    }

    @Test("the reading of the web's file sees a word, a word with holes, and a change")
    func reader() throws {
        let words = try WebWords(source: "x: T = {\n  a: 'one',\n  // a comment\n  b: { c: (n) => `has ${n} here`, d: 'it\\'s' },\n}")
        #expect(words.text("a") == "one" && words.text("b.c", "3") == "has 3 here" && words.text("b.d") == "it's")
        #expect(words.text("b") == nil && words.text("z") == nil)
        #expect(throws: WebWords.ReadError.self) { try WebWords(source: "x = { a: 3 }") }
    }
}
