import Testing

@testable import AgencyModel

@Suite("The words of the thread and comments drawer say the counts, and say none when there are none")
struct DrawerWordsTests {
    @Test("a tab says its count only when it has something, so that 0 is never shown as a number the node did not give")
    func tabs() {
        #expect(Ja.InboxItem.thread(0) == "スレッド")
        #expect(Ja.InboxItem.thread(3) == "スレッド（3）")
        #expect(Ja.InboxItem.pageComments(0) == "ページへのコメント")
        #expect(Ja.InboxItem.pageComments(2) == "ページへのコメント（2）")
    }

    @Test("the button that opens the drawer says both counts, the words of the web's")
    func opener() {
        #expect(Ja.InboxItem.openDrawer(messages: 4, comments: 1) == "スレッド（4）とページへのコメント（1）")
        #expect(Ja.InboxItem.drawer == "スレッドとページへのコメント")
    }
}
