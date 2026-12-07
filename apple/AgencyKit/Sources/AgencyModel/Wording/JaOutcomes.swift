import Foundation

extension Ja {
    /// The outcomes page: the owner's numbers for what the org measures, and how they moved after the work aimed at
    /// them shipped. The words are the web client's, so the two clients say the same. Nothing here says that the work
    /// moved a number: a reading is a correlation, and its line says so.
    public enum Outcomes {
        /// The name of the numbers the org measures.
        public static let title = "KPI"
        /// Said once on the page: what the numbers are for.
        public static let note = "指標の変化を読むための数値です。会計用ではありません。"
        public static let noNumber = "この期間の数値はありません。"
        public static let gap = "—"

        /// The cost of the same days under a KPI's numbers, in the web's words.
        public enum Cost {
            public static let title = "同じ日の費用"
            public static let series = "費用"
            public static func day(_ date: String, _ cost: String) -> String { "\(date): \(cost)" }
            public static let unavailable = "この期間の費用を読み込めませんでした。"
            public static let none = "この期間の費用は報告されていません。"
            public static let noCost = "費用の報告なし"
            public static func partial(_ count: Int) -> String { "報告できなかった \(count) チームを除きます。" }
        }

        public static func lastEntered(_ day: String) -> String { "最後に入れた数値: \(day)" }
        public static func lastNumber(_ value: String, day: String) -> String { "最後の数値: \(value)（\(day)）" }
        public static func trend(_ label: String) -> String { "\(label)の期間中の推移" }
        public static let chartNoData = "数値なし"
        /// The name of a list of a KPI's numbers by day.
        public static let listed = "数値"

        // MARK: Movement

        /// Which way is better for a KPI that says so, as the web's results tab words it.
        public static let higher = "高いほうが良い指標です。"
        public static let lower = "低いほうが良い指標です。"
        /// "11月3日 の 100 から +4 上がった。": the number before the period and its day, the change and the direction.
        public static func movementFrom(_ direction: String, change: String, base: String, day: String) -> String { "\(day) の \(base) から \(change) \(direction)。" }
        public static func movementSame(base: String, day: String) -> String { "\(day) の \(base) から変わっていません。" }

        public static let rose = "上がった"
        public static let fell = "下がった"
        public static let unchanged = "変わらず"
        public static let better = "良い方"
        public static let worse = "悪い方"

        /// "上がった +4ポイント（+10%）良い方": the direction, the change, the change as a share of where it began (left out when
        /// that was 0), and, when the KPI says which way is better, whether this is it. No change is only "変わらず".
        public static func movement(_ direction: String, change: String?, ratio: String?, tone: String?) -> String {
            guard let change else { return direction }
            return direction + " " + change + (ratio.map { "（\($0)）" } ?? "") + (tone ?? "")
        }

        // MARK: Readings, one line for each state

        /// What a ready reading says besides its numbers: that the number moved after the work, not that the work moved it.
        public static let correlation = "完了のあとで数値が動きました。この仕事が動かしたとは言えません。"
        public static let notShipped = "まだ完了していないため、比べる対象がありません。"
        public static let shipDateUnknown = "完了した日が分からないため、比べられません。"
        public static func noBaseline(day: String, windowDays: Int) -> String {
            "完了の前の \(windowDays) 日に数値がありません。\(day) 以前の日付の数値を入れてください。"
        }

        public static func tooEarly(readableFrom day: String, settleDays: Int) -> String {
            "まだ早すぎます。変化が出るまで \(settleDays) 日かかります。\(day) から読めます。"
        }

        public static func noFollowUp(windowDays: Int) -> String {
            "完了のあとの \(windowDays) 日に数値がなく、比べられません。これから入れても読めません。"
        }
        public static func tooFew(points: Int, needs: Int) -> String { "完了の前後の数値が足りません: \(points) / \(needs)" }
        /// A state a newer node has: nothing is claimed of it.
        public static let unreadable = "この読み取りは、このバージョンでは表示できない形です。"
        public static func overlap(_ epics: [String]) -> String { "同じ期間に完了した次の仕事とは区別できません: \(epics.joined(separator: ", "))" }

        /// The numbers of a ready reading: before and after the day the work shipped, each with its day.
        public static func ready(before: String, beforeDay: String, after: String, afterDay: String) -> String {
            "完了の前 \(before)（\(beforeDay)）→ 完了のあと \(after)（\(afterDay)）"
        }

        /// A change of a percent KPI is in points of that percent.
        public static let points = "ポイント"

        /// The names of the two periods the page offers.
        public static func period(_ days: Int) -> String { "\(days) 日" }
    }
}
