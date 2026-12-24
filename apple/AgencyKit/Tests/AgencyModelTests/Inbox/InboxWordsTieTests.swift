@testable import AgencyModel
import Foundation
import Testing

/// The inbox's words are the web's, letter for letter: each is read from `web/src/i18n/ja/inbox.ts`, so that a change on either side fails here, and a word the web adds
/// that the app does not draw yet does not fail here: the part that draws it compares it.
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
            ("kinds.request", [], W.heading(.request)),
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
            ("detail.missing", [], W.missing), ("detail.missingUnread", [], W.missingUnread),
            ("box.options", [], I.options), ("box.recommended", [], I.recommended), ("box.replyLabel", [], I.replyLabel), ("box.commentLabel", ["Lead"], I.commentLabel(from: "Lead")),
            ("box.decide", [], I.decide), ("box.reply", [], I.reply), ("box.decideWith", ["Yes"], I.decideWith("Yes")), ("box.replyWith", ["Yes"], I.replyWith("Yes")),
            ("box.comment", [], I.comment), ("box.needOption", [], I.needOption),
            ("box.overLimit", ["4,000", "1,204"], I.commentOverLimit(1204)),
            ("box.withSendKey", ["決める", "⌘"], I.withSendKey(I.decide)),
            ("bar.label", [], I.barLabel), ("bar.decideOrComment", [], I.decideOrComment), ("bar.comment", [], I.barComment), ("bar.sheet", [], I.sheetTitle), ("bar.close", [], I.close),
            ("thread.label", [], I.threadLabel), ("thread.you", [], I.you), ("thread.jumpToFirst", [], I.jumpToFirst), ("thread.showOlder", ["5"], I.showOlder(5)),
            ("thread.foldOlder", [], I.foldOlder),
            ("confirm.label", [], I.confirmLabel), ("confirm.title", [], I.confirmTitle), ("confirm.commentOnly", [], I.commentOnly), ("confirm.chose", ["Yes"], I.chose("Yes")),
            ("confirm.note", ["Thanks"], I.note("Thanks")), ("confirm.skip", [], I.confirmSkip), ("confirm.send", [], I.confirmSend), ("confirm.cancel", [], I.confirmCancel),
            ("decided.failed", [], I.decidedFailed), ("decided.resend", [], I.resend), ("decided.discard", [], I.discard),
            ("decided.refusedLead", [], I.decidedRefused), ("decided.discardNote", [], I.discardNote), ("decided.discardWordsNote", [], I.discardWordsNote), ("decided.signInEnded", [], I.decidedSignInEnded), ("decided.expired", [], I.decidedExpired),
            // A recent decision opened to read.
            ("decided.tag", [], I.Decided.tag), ("decided.decidedAt", ["5 分前"], I.Decided.decidedAt("5 分前")), ("decided.chosen", [], I.Decided.chosen),
            ("decided.yourNote", [], I.Decided.yourNote), ("decided.yourComment", [], I.Decided.yourComment), ("decided.noRequest", [], I.Decided.noRequest),
            ("decided.unreadable", ["HTTP 500"], I.Decided.unreadable("HTTP 500")), ("decided.missing", [], I.Decided.missing),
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

    @Test("each word of the list is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.inbox()
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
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

    @Test("the confirmation's hint is the web's with the device's own confirmation where the web says the browser, the one difference of the words")
    func confirmHint() throws {
        let web = try #require(try WebWords.inbox().text("confirm.hint"))
        let protections: [KeyProtection] = [.faceID, .touchID, .faceIDOrPasscode, .touchIDOrPasscode, .passcode, .touchIDOrPassword]
        for protection in protections {
            #expect(Ja.InboxItem.confirmHint(protection) == web.replacingOccurrences(of: "このブラウザで", with: Ja.Key.by(protection)), "\(protection)")
            #expect(Ja.InboxItem.confirmHint(protection) != web, "\(protection)")
        }
    }

    @Test("the reading of the web's file sees a word, a word with holes, and a change")
    func reader() throws {
        let words = try WebWords(source: "x: T = {\n  a: 'one',\n  // a comment\n  b: { c: (n) => `has ${n} here`, d: 'it\\'s' },\n}")
        #expect(words.text("a") == "one" && words.text("b.c", "3") == "has 3 here" && words.text("b.d") == "it's")
        #expect(words.text("b") == nil && words.text("z") == nil)
        #expect(throws: WebWords.ReadError.self) { try WebWords(source: "x = { a: 3 }") }
    }
}
