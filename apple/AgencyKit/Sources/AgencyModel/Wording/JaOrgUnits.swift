import Foundation

extension Ja {
    /// The org screen's tree of units. The word is 単位 on this screen (`docs/glossary.md`), and the words are the web's (`i18n/ja/orgUnits.ts`).
    public enum OrgUnits {
        public static let title = "単位"
        public static let treeLabel = "単位の木"
        public static func count(units: Int, members: Int) -> String { "単位 \(JaFormat.integer(units)) つ、メンバー \(JaFormat.integer(members)) 人" }
        /// The label of the units that stand above the row being read.
        public static let above = "上の単位"
        public static func moreAbove(_ hidden: Int) -> String { "… ほか \(JaFormat.integer(hidden)) 段上まで" }
        public static func showMore(_ shown: Int, rest: Int) -> String { "さらに \(JaFormat.integer(shown)) 件を表示（残り \(JaFormat.integer(rest))）" }
        public static func fold(_ name: String) -> String { "\(name)をたたむ" }
        public static func unfold(_ name: String) -> String { "\(name)を開く" }
        public static func level(_ level: Int) -> String { "\(level) 段目" }
        /// The mark on the person or agent who heads a unit, and on one who also sits in another unit.
        public static let head = "責任者"
        public static let also = "兼務"
        public static let loading = "単位を読み込み中です。"
        public static let emptyTitle = "まだ何もありません"
        public static let emptyText = "組織に単位ができると、ここに表示されます。"
        /// What is being read, for the failure that says it could not be.
        public static let what = "単位"
        /// What a node that does not give the chart of units (one that is too old, or an org not written in units) says in place of the tree.
        public static let oldNodeTitle = "ホームノードが古いようです"
        public static let oldNodeText = "組織の画面を出せません。ノードを更新すると出ます。"
    }
}
