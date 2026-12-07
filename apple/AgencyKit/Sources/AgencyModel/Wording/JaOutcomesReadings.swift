extension Ja.Outcomes {
    /// The section of the readings of the aims on the goal tab: the web's words (`outcomes.readings`).
    public enum Readings {
        public static let title = "読み取り"
        public static let lead = "チームの方針にある狙いごとに、仕事の完了の前と後で指標がどうだったかです。あなたの数値の計算で、相関であって、原因ではありません。"
        public static func team(_ label: String) -> String { "\(label) チーム" }
        public static func shipped(_ day: String) -> String { "\(day) 完了" }
        public static func aimedAt(_ kpi: String) -> String { "狙い: \(kpi)" }
    }
}
