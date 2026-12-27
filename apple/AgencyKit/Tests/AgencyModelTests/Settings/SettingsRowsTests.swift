import Foundation
import Testing

@testable import AgencyAPI
import AgencyKit
@testable import AgencyModel

@Suite("The settings are headings with a row for each screen the app has")
struct SettingsRowsTests {
    @Test("the headings and rows are in the owner's order, with only the rows this app has")
    func order() {
        #expect(SettingsGroups.standard.map(\.heading) == [nil, "セキュリティ", "つながり", "組織", "通知", "入力"])
        #expect(SettingsGroups.standard.map(\.rows) == [[.account], [.devices, .confirm, .recoveryKey], [.node, .speed], [.members, .history, .plugins], [.notice], [.voice]])
        #expect(SettingsGroups.first == .devices)
    }

    @Test("every row is under a heading once, and has a title")
    func complete() {
        let placed = SettingsGroups.standard.flatMap(\.rows)
        #expect(Set(placed) == Set(SettingsRow.allCases) && placed.count == SettingsRow.allCases.count)
        #expect(SettingsRow.allCases.map(Ja.Settings.title(of:)) == ["アカウント", "署名に使うブラウザとアプリ", "決める前の確認", "リカバリーキー", "ホームノード", "ノードの応答速度", "組織のメンバー", "組織の変更履歴", "プラグイン", "通知とウィジェット", "声で入力"])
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

    @Test("the voice row says off, on with the language it listens in, or that no language can be recognized")
    func voiceValue() {
        func text(_ voice: SettingsVoice) -> String? {
            SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", voice: voice).text(of: .voice)
        }
        #expect(text(.off) == "オフ" && text(.on(.japanese)) == "オン · 日本語" && text(.on(.english)) == "オン · English" && text(.unavailable) == "使えません")
    }

    private func sampleMetrics(withoutSeries: Bool = false, from file: String = #filePath) throws -> Metrics {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        var json = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("testdata/metrics.sample.json"))) as? [String: Any])
        if withoutSeries { json["series"] = [] }
        return try JSONDecoder().decode(Metrics.self, from: JSONSerialization.data(withJSONObject: json))
    }

    @Test("the speed row says the median of the node's reads, that nothing was measured, or that it could not be read, and nothing before the node has answered")
    func speedValue() throws {
        let measured = NodeSpeed(try sampleMetrics())
        let median = try #require(measured.inNodeReads?.p50)
        #expect(SettingsSpeed(.complete(.ready(measured))) == .median(Ja.NodeSpeed.bound(median)))
        #expect(SettingsSpeed(.complete(.ready(NodeSpeed(try sampleMetrics(withoutSeries: true))))) == .notMeasured)
        #expect(SettingsSpeed(.complete(.unavailable)) == .notMeasured)
        #expect(SettingsSpeed(.unreadable(failures: [ReadFailure(why: NodeSpeedStore.noReason)])) == .unreadable && SettingsSpeed(.unreadable(failures: [ReadFailure(why: "no")])) == .unreadable)
        #expect(SettingsSpeed(.loading) == .unread, "an answer that has not come is not nothing measured")
        #expect(SettingsSpeed.unread.text == nil && SettingsSpeed.notMeasured.text == "測定がありません" && SettingsSpeed.unreadable.text == "読み込めません")
        let values = SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", speed: .median("at most 25 ms"))
        #expect(values.text(of: .speed) == "at most 25 ms")
    }

    @Test("the notifications row follows what the system lets the app do, not only what the owner chose in the app")
    func noticeFollowsTheSystem() {
        func row(_ authorization: NotificationAuthorization?, isOn: Bool = true) -> String? {
            SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: isOn, homeNodeHost: "h", noticeAuthorization: authorization).text(of: .notice)
        }
        #expect(row(.authorized) == "オン" && row(.authorized, isOn: false) == "オフ")
        #expect(row(.denied) == "システムの設定でオフ", "the owner chose kinds, but the system says no: not オン")
        #expect(row(.denied, isOn: false) == "システムの設定でオフ")
        #expect(row(.notDetermined) == "オフ", "nothing is told until the system has been asked")
        #expect(row(nil) == "オン" && row(nil, isOn: false) == "オフ", "before the system is read the row says what the owner chose")
    }

    @Test("a value the node has not given yet is waited for with a bar, a list that could not be read says so, and a value the node will not give is not waited for")
    func waiting() {
        let unread = SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h")
        #expect(SettingsRow.allCases.filter(unread.isWaiting) == [.account, .devices, .recoveryKey, .speed, .members], "each is nil until read, and none is 0 or empty")
        #expect(SettingsRow.allCases.filter { unread.text(of: $0) == nil && !unread.isWaiting(for: $0) } == [.history, .plugins], "these rows are drawn only once the node has answered")
        let failed = SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", speed: .unreadable, people: .unreadable, isDevicesUnreadable: true)
        #expect(failed.text(of: .devices) == "読み込めません" && !failed.isWaiting(for: .devices) && !failed.isWaiting(for: .speed) && !failed.isWaiting(for: .members))
        let read = SettingsValues(deviceCount: 0, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", speed: .notMeasured, people: .counts(people: 1, agents: nil), recoveryKey: .state(.made), account: .named("Alice"))
        #expect(SettingsRow.allCases.allSatisfy { !read.isWaiting(for: $0) } && read.text(of: .devices) == "0 つ", "0 devices is read, not waited for")
    }

    @Test("the speed row is left out when there is no store, and for a viewer the node says is not its owner")
    @MainActor
    func speedOffered() async {
        #expect(SettingsGroups.offering(speed: nil, people: nil, history: nil, plugins: nil).flatMap(\.rows) == [.devices, .confirm, .node, .notice, .voice])
        struct Refusing: NodeSpeedSource {
            func metrics(days: Int, hourBuckets: Bool) async throws -> Metrics { throw NodeError.http(status: 403, message: nil) }
        }
        let store = NodeSpeedStore(source: Refusing())
        #expect(SettingsGroups.offering(speed: store, people: nil, history: nil, plugins: nil).flatMap(\.rows).contains(.speed), "until the node has said no")
        await store.refresh()
        #expect(store.isHidden && !SettingsGroups.offering(speed: store, people: nil, history: nil, plugins: nil).flatMap(\.rows).contains(.speed))
        #expect(SettingsGroups.offering(isSpeedOffered: true, isPeopleOffered: true, isHistoryOffered: true, isPluginsOffered: true, isRecoveryKeyOffered: true, isAccountOffered: true) == SettingsGroups.standard)
        #expect(SettingsGroups.offering(isSpeedOffered: false).flatMap(\.rows) == [.devices, .confirm, .node, .notice, .voice])
    }

    @Test("the sentence under a title is the web's")
    func leads() {
        #expect(Ja.Settings.lead(of: .devices) == "この名前のブラウザとアプリが、あなたの決定に署名できます。")
        #expect(Ja.Settings.lead(of: .confirm) == "決定に署名する前に、確認の画面を出すかどうかです。")
        #expect(Ja.Settings.lead(of: .node) == "あなた専用の窓口です。チームとのやりとりは、すべてここを通ります。")
        #expect(Ja.Settings.lead(of: .speed) == "ノードが測った速さと、この画面が測った速さです。")
        #expect(Ja.Settings.lead(of: .notice) == "あなたを待っているリクエストを、知らせる方法です。")
    }

    @Test("the confirmation's screen says what the switch does, in the mock's words")
    func confirmWords() {
        #expect(Ja.Settings.confirmSwitch == "決める前に、確認の画面を出す")
        #expect(Ja.Settings.confirmShown == "「決める」を押すと、確認の画面が出ます。")
        #expect(Ja.Settings.confirmHidden == "「決める」を押した瞬間に、署名して送ります。ただし、書き直された説明を読んだあとは、この設定にかかわらず確認が出ます。")
        #expect(Ja.Settings.confirmHint == "署名のあとは取り消せません。インボックスで確認の画面の「次回から、この確認を表示しない（設定でいつでも戻せます）」を入れると、ここがオフになります。")
        #expect(Ja.Settings.confirmHint.contains("「\(Ja.InboxItem.confirmSkip)」"), "the detail names the box by its own words, exactly")
    }
}
