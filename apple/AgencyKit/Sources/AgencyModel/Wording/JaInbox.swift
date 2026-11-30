import Foundation

extension Ja {
    /// The inbox: what waits for the owner, in the words of the owner's table.
    public enum Inbox {
        public static let title = "インボックス"
        /// The sentence that sums the inbox up, in the parts around its two numbers, so that a loading screen can leave the numbers as bars
        /// and keep the words.
        public static let summaryBeforeRequests = "あなた宛てのリクエストが "
        public static let summaryBetween = " 件あります。メンバー "
        public static let summaryAfterWaiting = " 人が返信を待っています。"
        public static func summary(requests: Int, waiting: Int) -> String {
            summaryBeforeRequests + "\(requests)" + summaryBetween + "\(waiting)" + summaryAfterWaiting
        }

        public static let filterAll = "すべて"
        public static let kindsLabel = "種類"

        public static func heading(_ kind: InboxKind) -> String {
            switch kind {
            case .decision: "判断が必要"
            case .question: "質問"
            case .sign: "署名が必要"
            }
        }

        public static let others = "ほかのメンバーの返信待ち"
        public static let recent = "最近の決定"
        public static let emptyTitle = "リクエストはありません"
        public static let emptyText = "チームから届くと、ここに表示されます。"
        public static let noMatchTitle = "条件に合うリクエストはありません"
        public static let noMatchText = "種類を変えるか、解除してください。"
        public static let clearConditions = "条件をすべて外す"
        public static let loading = "読み込み中です。"
        public static let readAgain = "もう一度読み込む"
        public static let signAt = "組織の鍵のノードで署名します"

        public static func from(_ name: String) -> String { "\(name) から" }
        public static func membersWaiting(_ count: Int) -> String { "メンバー \(count) 人が待っています" }
        public static let othersWaitingUnnamed = "ほかのメンバーの返信待ちです。読むことはできますが、答えることはできません。"
        public static func othersWaiting(_ name: String) -> String { "\(name) さんの返信待ちです。読むことはできますが、答えることはできません。" }
        public static func foldedGroup(_ heading: String, count: Int) -> String { "\(heading)、\(count) 件、たたんでいます" }
        public static func openGroup(_ heading: String, count: Int) -> String { "\(heading)、\(count) 件" }
    }
}
