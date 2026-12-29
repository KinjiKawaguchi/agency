import Foundation

extension Ja {
    /// What a phone that asked to be added tells its owner: how it gets approved, and why the codes are compared.
    /// The web client says the same (agency#157).
    public enum Pairing {
        public static let waitingHeading = "このアプリの登録を待っています"
        public static let codeCaption = "照合コード"
        public static let compare = "1文字でも違うときは、承認しないでください。知らないブラウザやアプリが登録されてしまいます。"
        public static let autoUpdate = "承認されると、この画面は自動で切り替わります。"
        public static let checkNow = "今すぐ調べる"
        /// Said once, in the inbox, when the app that was waiting has been added.
        public static let added = "このアプリを登録しました。リクエストを、ここから決められます。"

        /// Approve it from a device the person already has, named by its label.
        public static func fromDevices(_ labels: [String]) -> String {
            let places = labels.joined(separator: "」か「")
            return "「\(places)」で設定の「署名に使うブラウザとアプリ」を開き、次のコードと同じなら承認します。"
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
