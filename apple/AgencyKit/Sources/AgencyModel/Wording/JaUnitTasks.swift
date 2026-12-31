import AgencyAPI
import Foundation

extension Ja {
    /// The タスク tab of a unit's page: the words are the web's (`i18n/ja/unitTasks.ts`), compared by a test.
    public enum UnitTasks {
        public static let what = "タスク"
        public static let loading = "タスクを読み込み中です。"
        public static let switchLabel = "タスクかプロジェクトか"
        public static func tasks(_ count: String) -> String { "タスク \(count)" }
        public static func projects(_ count: String) -> String { "プロジェクト \(count)" }

        public enum Filters {
            public static let label = "絞り込み"
            public static let priority = "優先度"
            public static let assignee = "担当"
            public static let project = "プロジェクト"
            public static let all = "すべて"
            public static let unassigned = "担当なし"
            public static let noProject = "プロジェクトなし"
            public static let remove = "条件を外す"
        }

        /// The word of a state; one this app does not know says so.
        public static func state(_ state: TicketStatus) -> String {
            switch state {
            case .backlog: "バックログ"
            case .next: "次にやる"
            case .inProgress: "作業中"
            case .release: "リリース待ち"
            case .done: "完了"
            case .unknown: "このページが知らない状態"
            }
        }

        /// The word of a priority; none, and one this app does not know, say none, as the icon draws them.
        public static func priority(_ priority: TicketPriority?) -> String {
            switch priority {
            case .highest: "最優先"
            case .high: "高"
            case .medium: "中"
            case .low: "低"
            case .deferred: "後回し"
            case .unknown, nil: "なし"
            }
        }

        public static func priorityOf(_ name: String) -> String { "優先度 \(name)" }

        public enum Group {
            public static func fold(_ state: String, _ count: String) -> String { "\(state)、\(count)" }
            public static func more(_ rest: String) -> String { "さらに \(rest) 件" }
        }

        public enum Row {
            public static func team(_ name: String) -> String { "チーム \(name)" }
            public static func pullRequest(_ number: Int) -> String { "PR \(number)" }
            public static let unassigned = "担当なし"
        }

        public static func list(_ state: String) -> String { "\(state)のタスク" }

        /// The choice between the list by state and the board.
        public enum Layout {
            public static let label = "表示"
            public static let list = "一覧"
            public static let board = "ボード"
        }

        public static let showDone = "完了の列も出す"

        public enum Board {
            public static let label = "タスクのボード"
            public static func more(_ rest: String) -> String { "ほか \(rest) 件" }
        }

        public enum ProjectHeads {
            public static let project = "プロジェクト"
            public static let owner = "優先度・責任者"
            public static let done = "完了したタスク"
        }

        public static func progress(_ done: String, _ total: String) -> String { "\(done) / \(total)" }
        public static func progressOf(_ title: String) -> String { "\(title)の完了したタスク" }

        public enum Empty {
            public static let title = "このチームには、タスクがありません"
            public static let text = "ボードにタスクができると、ここに並びます。"
        }

        public enum NoTeam {
            public static let title = "このチームには、エージェントのチームがありません"
            public static let text = "エージェントのチームができると、そのボードのタスクが、ここに並びます。"
        }

        public enum NoMatch {
            public static let text = "条件に合うタスクはありません。"
            public static let remove = "条件を外す"
        }

        /// A task's detail: the properties and the text, the web's words (`detail.*`). What happened to the task lately comes with its own slice.
        public enum Detail {
            public static let back = "タスク"
            public static func backTo(_ where: String) -> String { "‹ \(`where`)" }
            public static let textOnBoard = "本文は、ボード（GitHub の issue）にあります。"
            public static let properties = "性質"
            public static let state = "状態"
            public static let priority = "優先度"
            public static let assignee = "担当"
            public static let lead = "責任者"
            public static let project = "プロジェクト"
            public static let none = "なし"
            public static let team = "チーム"
            public static let points = "ポイント"
            public static let pullRequests = "プルリクエスト"
            public static func openPullRequests(_ count: String) -> String { "\(count) 件が開いています" }
            public static let noPullRequests = "なし"
            public static let cannotChange = "（このボードは、ここからは変えられません）"
            /// The entry that clears the task's own priority, and the one for a task in a project, which then takes the project's.
            public static let clear = "外す"
            public static let clearToProject = "外す（プロジェクトに従う）"
            public static let notHandedOut = "配られません"
            public static func effectiveFromProject(_ name: String) -> String { "いま効いているのは、プロジェクトの「\(name)」" }
            public static func progress(_ done: String, _ total: String) -> String { "\(total) 件のうち \(done) 件が完了" }
            public static func progressEnd(_ total: String) -> String { "タスク \(total) 件（100%）" }
            public static func tally(_ done: String, _ rest: String) -> String { "完了 \(done) 件、残り \(rest) 件" }
            public static let noTasks = "このプロジェクトには、まだタスクがありません。"
            public static let aim = "狙い"
            public static let noAim = "このプロジェクトの狙いはまだありません。"
            public static func aimUnread(_ reason: String) -> String { "狙いを読めませんでした: \(reason)" }
            public static let readAgain = "もう一度読み込む"
            public static func noTargetOf(_ unit: String) -> String { "\(unit)には、この KPI の目標がありません。" }
        }

        public static let teamsMissing = "次のチームのタスクはここにありません:"
        public static func missing(_ team: String) -> String { "\(team) を読めませんでした" }
        public static func notNamed(_ team: String) -> String { "\(team) は、ノードの答えにありませんでした" }
    }
}
