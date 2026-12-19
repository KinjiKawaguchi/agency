import Foundation

extension Ja {
    /// What a phone that asked to be added tells its owner: how it gets approved, and why the codes are compared.
    /// The web client says the same (agency#157).
    public enum Pairing {
        public static let waitingHeading = "このアプリの追加を待っています"
        public static let codeCaption = "照合コード"
        public static let compare = "どちらの画面のコードも同じか確かめてください。1 文字でも違えば承認しないでください。違うコードを承認すると、知らないブラウザやアプリを追加してしまいます。"
        public static let autoUpdate = "承認されると、この画面は自動で切り替わります。"
        public static let checkNow = "今すぐ調べる"
        /// Said once, in the inbox, when the app that was waiting has been added.
        public static let added = "このアプリを追加しました。リクエストを、ここから決められます。"

        /// Approve it from a device the person already has, named by its label.
        public static func fromDevices(_ labels: [String]) -> String {
            let places = labels.count == 1 ? labels[0] : labels.joined(separator: "、") + " のどれか"
            return "\(places)で Agency を開き、「設定」の「署名に使うブラウザとアプリ」で、このコードのリクエストを承認してください。"
        }

        /// The account has no device yet: the node's machine approves the first one.
        public static func atTheNode(_ command: String) -> String {
            "ノードを動かしているマシンで、「\(command)」を実行し、表示されたコードを確かめて承認してください。"
        }

        public static func instruction(_ approval: ApprovalWay) -> String {
            switch approval {
            case .fromDevices(let labels): fromDevices(labels)
            case .atTheNode(let command): atTheNode(command)
            }
        }
    }
}
