import Testing

@testable import AgencyModel

@Suite("The line under a request's mock")
struct MockNoticeTests {
    @Test("a page being made ready says so, and a page that is drawn says nothing")
    func preparingAndPage() {
        #expect(Ja.Mock.notice(for: .preparing) == "モックを準備しています")
        #expect(Ja.Mock.notice(for: .page("<p>x</p>")) == nil)
    }

    @Test("a mock that could not be drawn says why, in words of its own for each reason, and that the author's words stand in its place")
    func failed() throws {
        let reasons: [MockFrameState.Reason] = [.takeOutFailed, .couldNotLoad, .navigated]
        let lines = try reasons.map { try #require(Ja.Mock.notice(for: .fallback($0))) }
        #expect(Set(lines).count == 3, "no two reasons share a line")
        #expect(lines[0] == "モックを表示できませんでした。ページを安全な形に整えられませんでした。作者の説明を代わりに表示しています。")
        #expect(lines[1] == "モックを表示できませんでした。ページを読み込めませんでした。作者の説明を代わりに表示しています。")
        #expect(lines[2] == "モックを表示できませんでした。ページが別の場所へ移ろうとしたので、止めました。作者の説明を代わりに表示しています。")
    }

    @Test("the line follows the state: made ready, then drawn or failed")
    func follows() {
        #expect(Ja.Mock.notice(for: MockFrameState.preparing.after(.takenOut("<p>x</p>"))) == nil)
        #expect(Ja.Mock.notice(for: MockFrameState.preparing.after(.takenOut(nil))) == Ja.Mock.failed(.takeOutFailed))
        #expect(Ja.Mock.notice(for: MockFrameState.preparing.after(.loadFailed)) == Ja.Mock.failed(.couldNotLoad))
    }
}
