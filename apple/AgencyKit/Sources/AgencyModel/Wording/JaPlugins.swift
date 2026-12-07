import Foundation

extension Ja {
    /// What a unit's plugin panel says of its state and of its rules, in the words of the approved mocks (v28) that the web draws.
    public enum Plugins {
        /// What a panel says in the place of its answer, one line each: the first is the sentence, the rest are said smaller under it. A current answer says nothing.
        public static let waiting = "最初の読み取りを待っています。"

        /// A last good answer that is old: its time, and that it is not the number now.
        public static func stale(at time: String?) -> [String] {
            [time.map { "読めた最後の答えです（\($0)）。今の数字ではありません。" } ?? "読めた最後の答えです。今の数字ではありません。", "次の読み取りで、もう一度読みます。"]
        }

        public static let timedOut = ["読み取りが時間内に終わりませんでした。"]
        public static let failed = ["読み取りに失敗しました。"]
        public static let badAnswer = ["プラグインの答えを読めませんでした。"]
        public static let keyMissing = ["外のサービスの鍵が、このノードにありません。", "ノードに鍵を入れると、読めます。"]
        public static let settingsChanged = ["プラグインの設定項目が変わったため、読んでいません。", "「設定」から付け直してください。"]
        /// A reason this release does not know, or none: said as a figure that was not read is.
        public static let cannotRead = ["読めません。"]

        /// Where a rule stands, as the node decides it.
        public static let kept = "守れています"
        public static let broken = "守れていません"
        public static let noLimit = "決めていません"
        public static let notRead = "読めていません"
    }
}
