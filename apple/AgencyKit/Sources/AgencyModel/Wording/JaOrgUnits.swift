import Foundation

extension Ja {
    /// The org screen's tree of units. The word is チーム on this screen (`docs/glossary.md`), and the words are the web's (`i18n/ja/orgUnits.ts`).
    public enum OrgUnits {
        public static let title = "チーム"
        public static let treeLabel = "チームの木"
        public static func count(units: Int, members: Int) -> String { "チーム \(JaFormat.integer(units)) つ、メンバー \(JaFormat.integer(members)) 人" }
        /// What a seat's dashed circle means: the tooltip of a seat's row and of the count of seats, never written beside either.
        public static let notJoined = "未参加"
        /// A seat's row for the screen reader, which sees no circle.
        public static func seatLabel(_ name: String) -> String { "\(name)、\(notJoined)" }
        /// The count of seats for the screen reader.
        public static func seatsCount(_ count: Int) -> String { "\(notJoined) \(JaFormat.integer(count))" }
        /// The label of the units that stand above the row being read.
        public static let above = "上のチーム"
        public static func moreAbove(_ hidden: Int) -> String { "… ほか \(JaFormat.integer(hidden)) 段上まで" }
        public static func showMore(_ shown: Int, rest: Int) -> String { "さらに \(JaFormat.integer(shown)) 件を表示（残り \(JaFormat.integer(rest))）" }
        public static func fold(_ name: String) -> String { "\(name)をたたむ" }
        public static func unfold(_ name: String) -> String { "\(name)を開く" }
        public static func level(_ level: Int) -> String { "\(level) 段目" }
        public static let loading = "チームを読み込み中です。"
        public static let emptyTitle = "まだ何もありません"
        public static let emptyText = "組織にチームができると、ここに表示されます。"
        /// What is being read, for the failure that says it could not be.
        public static let what = "チーム"
        /// What a node that does not give the chart of units (one that is too old, or an org not written in units) says in place of the tree.
        public static let oldNodeTitle = "ホームノードが古いようです"
        public static let oldNodeText = "組織の画面を出せません。ノードを更新すると出ます。"
    }
}
