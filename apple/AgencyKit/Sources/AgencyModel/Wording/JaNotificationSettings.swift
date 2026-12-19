import Foundation

extension Ja {
    /// The settings of what the app tells the owner (agency#167).
    public enum NotificationSettings {
        public static let appOpenHeading = "アプリを開いているとき"
        public static let appOpenFooter = "画面の上に表示します。"
        public static let appClosedHeading = "アプリを閉じているとき"
        public static let appClosedFooter = "アプリを閉じているときも通知します。通知されるのは、リクエスト、ブラウザやアプリの追加、断られた決定です。通知を許可していないときは、システムの設定で許可してください。"

        /// The system keeps the app from telling the owner: said at the top of the page, with the way to the system's settings.
        public static let systemOff = "iPhone や Mac の設定で通知がオフです。オンにするまで、アプリを閉じているときは知らせられません。"
        public static let openSettings = "設定を開く"
        /// Not asked yet: the button asks the system, which shows its own question.
        public static let notAsked = "通知をオンにすると、アプリを閉じているときも、リクエストを知らせます。"
        public static let turnOn = "通知をオンにする"
        public static let requestsOnly = "このホームノードは、リクエストの通知だけを送ります。"

        public static func title(of kind: EventKind) -> String {
            switch kind {
            case .request: "リクエストがあなたを待っているとき"
            case .participant: "メンバーがあなたの返事を待っているとき"
            case .blocked: "仕事が止まったとき"
            case .device: "ブラウザやアプリが追加を待っているとき"
            case .decision: "決定に変化があったとき"
            }
        }

        public static func title(of kind: PushKind) -> String {
            switch kind {
            case .request: title(of: EventKind.request)
            case .device: title(of: EventKind.device)
            case .decision: "決定が断られたとき"
            case .reply: "エージェントが返信したとき"
            case .teamNode: "チームのノードが応答しなくなったとき、また応答したとき"
            case .unit: "エージェントが委任された単位を変えたとき"
            case .rule: Plugins.onBrokenLabel
            }
        }
    }
}
