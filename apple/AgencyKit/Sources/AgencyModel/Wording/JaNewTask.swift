import Foundation

extension Ja {
    /// Asking for a new task from the unit page's head, in the web's words (`newTask` of `web/src/i18n/ja/unitTasks.ts`, `page.actionsLabel` of `orgUnits.ts` and `recent.newTicket*`,
    /// `paper.*` of `desk.ts`). `UnitTasksWordsTieTests` and `NewTaskWordsTieTests` tie each word to the web's.
    public enum NewTask {
        public static let open = "新しいタスク"
        public static let title = "題"
        public static func count(_ typed: String, _ most: String) -> String { "\(typed) / \(most)" }
        public static func tooLong(_ most: String) -> String { "題は \(most) 字までです。" }
        public static let hidden = "題には、改行や、見えない文字は使えません。"
        public static let team = "チーム"
        public static let project = "プロジェクト"
        public static let noProject = "プロジェクトなし"
        public static let priority = "優先度"
        public static let noPriority = "なし"
        public static let create = "作る"
        public static let cancel = "やめる"
        /// The group of the unit page's head that holds its actions.
        public static func actionsLabel(_ name: String) -> String { "\(name)の操作" }

        /// What Face ID says it is for: the action, then the title.
        public static func faceIDReason(_ title: String) -> String { "タスクを作る: \(title)" }
        /// What the tray says was asked: a new task, with its priority when it has one.
        public static func asked(priority: String?) -> String { priority.map { "新しいタスク、優先度「\($0)」。" } ?? "新しいタスク。" }
        /// The words for a team's node that refused the task: its own board does not take it, or the viewer is not the team's owner.
        public static func refusal(status: Int?) -> String? {
            switch status {
            case 404: "このチームのボードは、ここからはタスクを受け付けません。"
            case 403: "このタスクを作れるのは、このチームの既定の回答者だけです。"
            default: nil
            }
        }
        public static let notSent = "タスクを送れませんでした。"
    }
}
