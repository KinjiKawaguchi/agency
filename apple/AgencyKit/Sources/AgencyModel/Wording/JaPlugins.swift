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

        // MARK: The panel's head

        /// The line under a panel's name: what it reads and how often, and for a plugin attached to a unit above, where.
        public static func meta(reads: String, every: String, attachedTo unit: String?) -> String {
            (["プラグイン", reads, every] + (unit.map { ["\($0)に付いています"] } ?? [])).joined(separator: " · ")
        }

        /// `1 時間ごと` from a read every 3,600 seconds: in the largest of days, hours and minutes that holds it whole, else in minutes.
        public static func every(seconds: Int) -> String {
            if seconds >= 86_400, seconds % 86_400 == 0 { return "\(seconds / 86_400) 日ごと" }
            if seconds >= 3_600, seconds % 3_600 == 0 { return "\(seconds / 3_600) 時間ごと" }
            return "\(seconds / 60) 分ごと"
        }

        /// What the owner calls them: the noun of a sentence that says one could not be read.
        public static let name = "プラグイン"
        /// Said of the "!" beside a unit in the org tree.
        public static let markLabel = "プラグインの決まりを守れていません"
        public static let detach = "外す"
        public static let add = "＋ プラグインを足す"

        // MARK: The sheet that adds a plugin

        public static let addTitle = "プラグインを足す"
        public static func addIn(_ unit: String) -> String { "\(unit)に付けます。下の単位にも出ます。" }
        public static let alreadyAttached = "（付いています）"
        public static let confirmAdd = "足す"
        public static let cancel = "やめる"
        public static let noneInstalled = "入れてあるプラグインが、まだありません。"

        // MARK: Taking one off

        public static func detachLabel(_ plugin: String) -> String { "\(plugin)を外す" }

        // MARK: The rules on the 目標 tab

        public static let rulesTitle = "守る決まり"
        /// Under the heading when the unit also has targets for its KPIs.
        public static let rulesApartFromKpi = "KPI の目標とは別に、プラグインが読む決まり"
        /// `いま 198 日 · 上限 7 日`: the figures the node gave.
        public static func figures(now: String, limit: String) -> String { "いま \(now) · 上限 \(limit)" }
        public static let noLimitGiven = "上限がありません"
        /// A rule of a plugin attached to a unit above: where.
        public static func attachedAbove(_ unit: String) -> String { "\(unit)に付いています" }
    }
}
