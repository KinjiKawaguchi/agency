import AgencyAPI
import Foundation

extension Ja.Settings {
    /// The screen of the row 組織の変更履歴: each change of an org the node keeps, newest first, with when it was signed and what it changed.
    public enum History {
        public static func version(_ number: Int) -> String { "#\(number)" }

        public static let empty = "このノードは、この組織の変更を保管していません。"
        public static let noChanges = "変更はありません"
        public static let notKept = "このノードには、この記録がありません。"
        public static let fork = "ひとつ前の変更に続いていません: 組織の変更履歴がここで分かれています。"
        public static func comparedWith(_ number: Int) -> String { "間の記録がこのノードにないため、変更は#\(number)からの分です。" }

        /// What the node's check of the signature says, when it is not that it is valid (a valid signature is the usual and has no line).
        public static func signature(_ signature: HistoryEntry.Signature) -> String? {
            switch signature {
            case .valid: nil
            case .invalid: "署名は正しくありません: 署名のあとに内容が変えられたか、組織の鍵が署名していません"
            case .notChecked: "署名は確かめていません: ひとつ前の変更の記録が、このノードにありません"
            }
        }

        /// Whose key signed a change whose signature is valid: the node's own line for the signer, drawn as it gave it.
        public static func signedBy(_ signer: String) -> String { "署名した鍵: \(signer)" }

        public static let unreadable = "読み込めません。"
    }
}
