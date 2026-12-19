import Foundation

extension Ja.OrgUnits {
    /// The search over the org's tree.
    public enum Search {
        public static let placeholder = "単位やメンバーを検索"
        public static let none = "見つかりません。"
        /// What VoiceOver says of the list of matches.
        public static let resultsLabel = "検索結果"
        /// Between the names of the units above a match.
        public static let pathSeparator = " › "
    }
}
