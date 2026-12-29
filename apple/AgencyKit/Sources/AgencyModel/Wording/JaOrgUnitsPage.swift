import Foundation

extension Ja.OrgUnits {
    /// The page of one unit (`i18n/ja/orgUnits.ts`, `page`): its head and the tabs of what the unit has.
    public enum Page {
        /// What VoiceOver says of the tabs, before the tab: the unit's name and its page.
        public static func tabsLabel(_ name: String) -> String { "\(name)のページ" }
        /// The way back to the tree on a phone, where the page is a screen of its own.
        public static let back = "チーム"
        public static func head(_ name: String) -> String { "責任者: \(name)" }
        /// The crumbs over a unit's page: the units above it, from the highest, with these between them and this for those folded away above.
        public static let crumbsSeparator = "›"
        public static let crumbsHidden = "…"
        public static let notFoundTitle = "このチームはありません"
        public static let notFoundText = "組織にこのチームがありません。"
        /// Beside the tree, where no unit is chosen yet.
        public static let choose = "チームを選んでください。"
        public static let state = "状態"
        public static let tasks = "タスク"
        public static let budget = "予算"
        public static let goal = "目標"
        public static let results = "成果"
    }
}
