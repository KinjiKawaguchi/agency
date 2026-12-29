import Foundation
import Testing

/// What a tie test holds the app to: a word the app says must be the web's, and a key the app compares must be on the web; a word the web has that the app does not
/// compare is the app's not drawing it yet, and is not a failure. So a change of the web's words alone never fails the Apple package, and a slice that draws a word
/// brings its comparison with it.
@Suite("The web's words and the app's: where they must agree")
struct WebWordsRuleTests {
    private let web = try! WebWords(source: """
    export const unitTasks = {
      title: 'タスク',
      group: { more: (count: string) => `さらに ${count} 件` },
      newTask: { title: '新しいタスク' },
    }
    """)

    @Test("the inbox compares the frame and the details, and rejects missing or overlapping words")
    func inboxParts() throws {
        let desk = try WebWords(source: "const desk = { inbox: { title: '一覧' } }")
        let details = try WebWords(source: "const inboxDetails = { detail: { back: '戻る' } }")
        let request = try WebWords(source: "const requestText = { explanation: { source: '出典' } }")
        let native = try WebWords(source: "const nativeInbox = { settings: { on: '表示する' } }")
        let inbox = try WebWords(inbox: details, desk: desk, parts: [request, native])
        #expect(inbox.mismatches([("title", [], "一覧"), ("detail.back", [], "戻る"), ("explanation.source", [], "出典"), ("settings.on", [], "表示する")]).isEmpty)
        #expect(throws: WebWords.ReadError.self) { try WebWords(inbox: details, desk: web, parts: [request]) }
        #expect(throws: WebWords.ReadError.self) { try WebWords(inbox: web, desk: desk, parts: [request]) }
        #expect(throws: WebWords.ReadError.self) { try WebWords(inbox: details, desk: desk, parts: [request, details]) }
    }

    @Test("a word the app says that is the web's is no difference, with a hole filled and a word in an object")
    func same() {
        #expect(web.mismatches([("title", [], "タスク"), ("group.more", ["20"], "さらに 20 件")]).isEmpty)
    }

    @Test("a word the app says that is not the web's is a difference, and says both")
    func differs() {
        let found = web.mismatches([("title", [], "仕事")])
        #expect(found == ["title: the app says 仕事, the web says タスク"])
    }

    @Test("a key the app compares that the web does not have fails: a key misspelled, or a word the web dropped, is never taken for a word not drawn yet")
    func keyNotOnTheWeb() {
        #expect(web.mismatches([("titel", [], "タスク")]) == ["titel: the web has no such word"])
        #expect(web.mismatches([("newTask.titel", [], "新しいタスク")]) == ["newTask.titel: the web has no such word"])
    }

    @Test("a word the web has that the app does not compare is no difference: a web-only change of the words does not fail the app")
    func webOnlyWords() {
        #expect(web.mismatches([("title", [], "タスク")]).isEmpty, "the web also has group.more and newTask.title")
        #expect(web.mismatches([]).isEmpty)
    }
}
