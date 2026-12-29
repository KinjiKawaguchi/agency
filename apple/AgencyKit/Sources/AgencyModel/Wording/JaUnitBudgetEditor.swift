import Foundation

extension Ja {
    /// Setting and removing a unit's weekly budget from the 予算 tab, in the web's words (`web/src/i18n/ja/unitBudgetEditor.ts`). `UnitBudgetEditorWordsTieTests` ties each word to the web's.
    public enum UnitBudgetEditor {
        public static let setBudget = "予算を決める"
        public static let editBudget = "編集"
        public static func sheetTitle(_ unit: String) -> String { "\(unit)の週次予算" }
        public static let input = "1 週間の予算（米ドル、整数）"
        public static let invalid = "0 以上の整数（米ドル）で入れてください。"
        public static let root = "いちばん上のチームです。"
        public static func parentUnset(_ parent: String) -> String { "上のチーム（\(parent)）の予算は、まだ決まっていません。" }
        public static func parent(_ parent: String, _ cap: String, _ others: String) -> String { "上のチーム（\(parent)）の予算は \(cap)、ほかのチームに \(others) 配っています。" }
        public static func draftOver(_ total: String, _ cap: String) -> String { "この値だと、配った合計が \(total) になり、上のチームの予算 \(cap) を超えます。変更は送れます。" }
        public static let request = "変更を送る"
        public static let cancel = "やめる"
        public static let remove = "予算を外す"
        public static let waitingSignature = "署名を待っています"
        public static func setting(_ amount: String) -> String { "週次予算を \(amount) にする変更が、組織の鍵の署名を待っています。" }
        public static let removing = "週次予算を外す変更が、組織の鍵の署名を待っています。"
        public static func stays(_ amount: String) -> String { "署名されるまで、今の \(amount) のままです。" }
        public static let staysUnset = "署名されるまで、このチームの週次予算は決まっていません。"
        public static let inInbox = "インボックスの「署名が必要」に出ています。"
        public static let busy = "ノードがいま、受け取れません。少し待って、もう一度送ってください。"
        public static let heldOverAllocation = "署名されると、配った分が、このチームの予算を超えます"
        public static func heldOverAllocationDetail(_ given: String, _ cap: String) -> String { "下のチームの予算の合計 \(given)、署名後のこのチームの予算 \(cap)。" }
        public static let overAllocation = "配った分が、このチームの予算を超えています"
        public static func overAllocationDetail(_ given: String, _ cap: String) -> String { "下のチームの予算の合計 \(given)、このチームの予算 \(cap)。" }
    }
}
