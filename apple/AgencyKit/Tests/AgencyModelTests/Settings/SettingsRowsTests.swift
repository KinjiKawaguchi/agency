import Testing

@testable import AgencyModel

@Suite("The settings are four headings with a row for each screen the app has")
struct SettingsRowsTests {
    @Test("the headings and rows are in the owner's order, with only the rows this app has")
    func order() {
        #expect(SettingsGroups.standard.map(\.heading) == ["セキュリティ", "つながり", "通知"])
        #expect(SettingsGroups.standard.map(\.rows) == [[.devices, .confirm], [.node, .speed], [.notice]])
        #expect(SettingsGroups.first == .devices)
    }

    @Test("every row is under a heading once, and has a title")
    func complete() {
        let placed = SettingsGroups.standard.flatMap(\.rows)
        #expect(Set(placed) == Set(SettingsRow.allCases) && placed.count == SettingsRow.allCases.count)
        #expect(SettingsRow.allCases.map(Ja.Settings.title(of:)) == ["署名に使うブラウザとアプリ", "決める前の確認", "ホームノード", "ノードの応答速度", "通知とウィジェット"])
    }

    @Test("a row says at its right end only what the app knows")
    func values() {
        let known = SettingsValues(deviceCount: 3, isConfirmationRequired: true, isNoticeOn: false, homeNodeHost: "home.acme.example")
        #expect(known.text(of: .devices) == "3 つ" && known.text(of: .confirm) == "表示する")
        #expect(known.text(of: .node) == "home.acme.example" && known.text(of: .notice) == "オフ" && known.text(of: .speed) == nil)
        let unread = SettingsValues(deviceCount: nil, isConfirmationRequired: false, isNoticeOn: true, homeNodeHost: "h")
        #expect(unread.text(of: .devices) == nil, "a count that has not been read is not 0")
        #expect(unread.text(of: .confirm) == "表示しない" && unread.text(of: .notice) == "オン")
    }

    @Test("the sentence under a title is the mock's, and the notices screen has none")
    func leads() {
        #expect(Ja.Settings.lead(of: .devices) == "この名前のブラウザとアプリが、あなたの決定に署名できます。")
        #expect(Ja.Settings.lead(of: .confirm) == "決める前に、内容を確かめる画面を出すかどうかです。")
        #expect(Ja.Settings.lead(of: .node) == "あなた専用の窓口です。チームとのやりとりは、すべてここを通ります。")
        #expect(Ja.Settings.lead(of: .speed) == "ノードが測った速さと、この画面が測った速さです。")
        #expect(Ja.Settings.lead(of: .notice) == nil)
    }

    @Test("the confirmation's screen says what the switch does, in the mock's words")
    func confirmWords() {
        #expect(Ja.Settings.confirmSwitch == "決める前に、確認の画面を出す")
        #expect(Ja.Settings.confirmShown == "「決める」を押すと、確認の画面が出ます。")
        #expect(Ja.Settings.confirmHidden == "「決める」を押した瞬間に、署名して送ります。")
        #expect(Ja.Settings.confirmHint == "署名のあとは取り消せません。インボックスで確認の画面の「次回から表示しない」を入れると、ここがオフになります。")
    }
}
