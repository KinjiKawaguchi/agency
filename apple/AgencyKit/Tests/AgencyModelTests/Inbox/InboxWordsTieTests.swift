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
        return [
            ("title", [], W.title),
            ("summary", ["3", "4"], W.summary(requests: 3, waiting: 4)),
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
            ("applied.none", [], W.noMatches),
            ("card.from", ["Lead"], W.from("Lead")),
            ("card.waiting", ["2"], W.membersWaiting(2)),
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
        ]
    }

    /// What the web says that this app does not say in the inbox's list yet, each in a part of the inbox that comes with its own words: the open request, the box to
    /// decide, the bar, the posts, the confirmation, what was decided, the explanation, and the list's sort order, the words of a hit and the web's own failure
    /// title (the app's failure is the desk's banner).
    private static let notInTheListYet: Set<String> = [
        "card.posts", "card.newReplies", "filters.sort", "filters.sortRecent", "filters.sortWaiting", "applied.matching", "card.hit", "card.hitFirst", "card.hitDocument", "card.hitOption", "failed.title",
        "detail.back", "detail.from", "detail.blocked", "detail.onlyThisTeam", "detail.nothingOpen", "detail.signHere", "detail.copy", "detail.copied",
        "box.options", "box.recommended", "box.replyLabel", "box.commentLabel", "box.decide", "box.reply", "box.decideWith", "box.replyWith", "box.comment", "box.needOption", "box.keys",
        "bar.label", "bar.decideOrComment", "bar.comment", "bar.sheet", "bar.close",
        "thread.label", "thread.you", "thread.writing", "thread.jumpToFirst", "thread.showOlder", "thread.foldOlder",
        "confirm.label", "confirm.title", "confirm.commentOnly", "confirm.chose", "confirm.note", "confirm.hint", "confirm.skip", "confirm.send", "confirm.cancel",
        "decided.commentOnly", "decided.failed", "decided.resend", "decided.discard", "decided.failedNote",
        "explanation.background", "explanation.about", "explanation.whyNow", "explanation.ifNobodyDecides", "explanation.terms", "explanation.caution", "explanation.done", "explanation.todo",
        "decided.discardFor", "decided.resendFor", "thread.chose", "thread.readDocument",
        "explanation.changed", "explanation.changedRead", "explanation.deltaTo", "explanation.effectBetter", "explanation.effectWorse", "explanation.recommended", "explanation.source",
        "settings.hint", "settings.label", "settings.off", "settings.offNote", "settings.on", "settings.onNote", "settings.title",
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

    @Test("the reading of the web's file sees a word, a word with holes, and a change")
    func reader() throws {
        let words = try WebWords(source: "x: T = {\n  a: 'one',\n  // a comment\n  b: { c: (n) => `has ${n} here`, d: 'it\\'s' },\n}")
        #expect(words.text("a") == "one" && words.text("b.c", "3") == "has 3 here" && words.text("b.d") == "it's")
        #expect(words.text("b") == nil && words.text("z") == nil)
        #expect(throws: WebWords.ReadError.self) { try WebWords(source: "x = { a: 3 }") }
    }
}
