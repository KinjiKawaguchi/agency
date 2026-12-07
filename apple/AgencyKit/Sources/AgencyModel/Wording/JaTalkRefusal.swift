import Foundation

extension Ja.Talk {
    /// The line under a message of the owner's that the team's node refused or let expire: the web's words (`talkRefusal`), with the name of this device where the web says
    /// the browser. The lines are never the node's sentence.
    public enum Refusal {
        public static let lead = "届きませんでした。"
        public static let writeAgain = "書き直す"
        public static let howToFix = "直し方"
        public static let seeAgents = "話せるエージェントを見る"

        /// Which device the app is on, as the words name it: never 端末.
        public enum Device: Sendable {
            case iPhone, iPad, mac

            public var named: String {
                switch self {
                case .iPhone: "この iPhone"
                case .iPad: "この iPad"
                case .mac: "この Mac"
                }
            }
        }

        public static func line(_ refusal: MessageRefusal, on device: Device) -> String {
            switch refusal {
            case .custody: "\(device.named) の鍵は、このチームが受け付ける場所にありません。"
            case .expired: "エージェントが受け取る前に、期限が切れました。"
            case .takesNone: "このチームは、いま、メッセージを受け付けていません。"
            case .ownerOnly: "このチームのエージェントに書けるのは、既定の回答者だけです。"
            case .noAgent: "このエージェントは、いま、メッセージを受け付けていません。"
            case .runtime(nil): "チームのランタイムが受け付けませんでした。"
            case .runtime(let reason?): "チームのランタイムが受け付けませんでした（\(reasonWords(reason))）。"
            case .node: "チームのノードが受け付けませんでした。"
            }
        }

        public static func reasonWords(_ reason: MessageRefusal.RuntimeReason) -> String {
            switch reason {
            case .signature: "署名が合いません"
            case .device: "署名に使うブラウザとアプリが、登録と合いません"
            case .definition: "チームの定義と合いません"
            case .malformed: "メッセージの形が正しくありません"
            }
        }
    }
}
