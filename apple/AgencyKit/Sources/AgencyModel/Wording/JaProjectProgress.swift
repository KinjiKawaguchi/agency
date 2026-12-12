import Foundation

extension Ja {
    /// The bars of each project's progress on a unit's tasks, in the web's words (`web/src/i18n/ja/projectProgress.ts` and `durationUnits.ts`). `ProjectProgressWordsTieTests` ties each word to
    /// the web's.
    public enum ProjectProgress {
        public static let what = "進み"
        public static let label = "プロジェクトごとの、この 24 時間の進み"
        public static func projects(_ count: String) -> String { "\(count) プロジェクト" }
        public enum Windows {
            public static let lastHour = "1 時間以内"
            public static func between(_ from: String, _ to: String) -> String { "\(from)〜\(to) 時間前" }
        }
        public static func picked(_ window: String, _ items: String, _ projects: String) -> String { "\(window)、進み \(items) 件、\(projects) プロジェクト" }
        public static func pickedStalled(_ projects: String, _ hours: String) -> String { "\(hours) 時間、進みがない \(projects) プロジェクト" }
        public static let clear = "選択を外す"
        public static func open(_ title: String) -> String { "\(title) を開く" }
        public static func rampFrom(_ hours: String) -> String { "\(hours) 時間前" }
        public static let rampTo = "今"
        public static func lastMove(_ duration: String) -> String { "\(duration)前" }
        public static func noMove(_ hours: String) -> String { "\(hours) 時間より前" }
        public static func stalled(_ hours: String) -> String { "\(hours) 時間、進みがありません" }
        public static func waiting(_ count: String) -> String { "待っているプルリクエスト: \(count)" }
        public static func tasksDone(_ done: String, _ total: String, _ inDay: String) -> String { "完了 \(done) / \(total)（この 24 時間に \(inDay)）" }
        public static func tasksOf(_ title: String, _ done: String, _ total: String, _ inDay: String) -> String { "\(title)、タスク \(total) 件のうち \(done) 件が完了、うち \(inDay) 件はこの 24 時間" }
        public static func bar(_ title: String, _ total: String) -> String { "\(title)、進み \(total) 件" }
        public static func segment(_ window: String, _ items: String) -> String { "\(window)、進み \(items) 件" }
        public static let failed = "進みを読み込めませんでした。"
        public static let reload = "進みを読み込み直す"
        public static let teamUnread = "このチームの進みを読み込めませんでした。"
        public static let cut = "一度に読み切れないほど動いたチームがあり、古い時間帯は実際より少なく数えています。"
        public static func minutes(_ value: String) -> String { "\(value)分" }
        public static func hours(_ value: String) -> String { "\(value)時間" }
        public static func days(_ value: String) -> String { "\(value)日" }
    }
}
