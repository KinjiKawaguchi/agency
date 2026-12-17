@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Words heard by voice input into the note of a request (agency#4662): they only write the draft, as typed words do.
extension DeskStoreTests {
    @Test("heard words go at the end of the note, after the separator unless the note already ends in a space")
    func dictationAppends() async {
        let store = makeStore()
        await store.refresh()
        store.appendDictated("お願いします", separator: "、", to: first)
        #expect(store.draft(for: first).text == "お願いします", "an empty note takes the words as they are")
        store.appendDictated("あとで", separator: "、", to: first)
        #expect(store.draft(for: first).text == "お願いします、あとで")
        store.setText("Go ", for: first)
        store.appendDictated("ahead", separator: " ", to: first)
        #expect(store.draft(for: first).text == "Go ahead", "a note that ends in a space gets no second one")
    }

    @Test("heard words that are only spaces write nothing, and the words are trimmed")
    func dictationTrims() async {
        let store = makeStore()
        await store.refresh()
        store.appendDictated(" \n ", separator: " ", to: first)
        #expect(store.draft(for: first).isEmpty)
        store.appendDictated("  はい \n", separator: " ", to: first)
        #expect(store.draft(for: first).text == "はい")
    }

    @Test("a request the desk does not hold is not written to, and voice does not listen for it")
    func dictationNeedsTheRequest() async {
        let store = makeStore()
        await store.refresh()
        #expect(store.canDictate(into: first))
        #expect(!store.canDictate(into: "acme:app:no-such"))
        store.appendDictated("はい", separator: " ", to: "acme:app:no-such")
        #expect(store.drafts["acme:app:no-such"] == nil)
    }

    @Test("what is sent is the note as it stood when send was pressed: a late word is not in it, and no other request's note gets it")
    func lateWordIsNotSent() async {
        let store = makeStore()
        await store.refresh()
        store.appendDictated("先に", separator: "、", to: first)
        let pressed = store.draft(for: first).sentText
        submitter.hold()
        await store.send(.answer(pressed), for: first)
        store.appendDictated("遅れて届いた言葉", separator: "、", to: first)
        #expect(sender.sent.count == 1 && sender.sent[0].text == "先に", "the signed words are the note at the press")
        #expect(store.draft(for: first).text.isEmpty, "the decided request's note is not written to")
        #expect(store.drafts.keys.allSatisfy { $0 != "acme:app:r-2" }, "and no other request's note holds it")
    }

    @Test("a request that has been decided is not written to, so that late words are never in the next one")
    func dictationStopsOnceDecided() async {
        let store = makeStore()
        await store.refresh()
        submitter.hold()
        await store.send(.answer("はい"), for: first)
        #expect(!store.canDictate(into: first))
        store.appendDictated("あとから", separator: " ", to: first)
        #expect(store.draft(for: first).text.isEmpty)
    }
}
