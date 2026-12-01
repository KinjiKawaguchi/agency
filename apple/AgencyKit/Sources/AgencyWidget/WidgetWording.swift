import Foundation

/// The words of the widgets, in Japanese, with the glossary's names (リクエスト, あなた宛てのリクエスト).
public enum WidgetWording {
    /// The widget's name in the gallery.
    public static let displayName = "あなた宛てのリクエスト"
    public static let description = "あなたの判断を待っているリクエストを表示します。"
    public static let nothingWaits = "待っているリクエストはありません。"
    public static let notSynced = "アプリを開くと表示されます。"
    public static let waitingLabel = "あなたを待っているリクエスト"
    /// The settings row that decides whether widgets show titles.
    public static let showTitles = "ウィジェットにタイトルを表示"
    public static let showTitlesFooter = "オフにすると、ウィジェットにはリクエストの種類と件数だけが出ます。タイトルもチーム名も、ウィジェットのデータに残しません。"
    public static let nodeHidesTitles = "このノードは、タイトルをブラウザやアプリに出さない設定です。ウィジェットにも出しません。"

    public static func count(_ count: Int) -> String { "\(count) 件" }
    public static func inline(_ count: Int) -> String { "リクエスト \(count) 件" }
    public static func more(_ count: Int) -> String { "ほか \(count) 件" }

    /// How long ago the app wrote the snapshot, once it is old enough to say.
    public static func updated(minutes: Int) -> String {
        minutes < 120 ? "\(minutes) 分前に更新" : minutes < 2 * 24 * 60 ? "\(minutes / 60) 時間前に更新" : "\(minutes / (24 * 60)) 日前に更新"
    }

    public static func kind(_ kind: WidgetRequest.Kind) -> String {
        switch kind {
        case .proposal: "判断が必要"
        case .question: "質問"
        case .pendingDecision: "判断が必要"
        case .other: "リクエスト"
        }
    }
}
