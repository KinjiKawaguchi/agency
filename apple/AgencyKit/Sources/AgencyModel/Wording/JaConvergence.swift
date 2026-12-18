import AgencyAPI

extension Ja {
    /// The region of the org screen that says which version of the org's definition each node holds, in the web's words (`web/src/i18n/ja/convergence.ts`, `docs/glossary.md` "Convergence").
    /// `ConvergenceWordsTieTests` ties each word to the web's.
    public enum Convergence {
        public static let title = "組織の構成と権限の反映状況"
        public static let what = "組織の構成と権限の反映状況"
        public static let loading = "組織のノードに、どの版を持っているかを問い合わせています。"
        public static func newest(_ version: String) -> String { "最新は版 \(version) です。" }
        public static func newestSince(_ version: String, _ when: String) -> String { "最新は版 \(version) です（\(when)から）。" }
        public static let thisNode = "このノード"
        public static func upToDate(_ version: String) -> String { "版 \(version)（最新）" }
        public static func behind(_ version: String, _ newest: String) -> String { "版 \(version)（最新は版 \(newest)）" }
        public static func tookAt(_ when: String) -> String { "\(when)に受け取りました" }
        public static let late = "10 分以上遅れています"
        public static func notOffered(_ release: String) -> String { "そのノードのリリース \(release) は、どの版を持っているかを返しません。そのノードを更新すると表示されます。" }

        /// Why a node could not be read, by the code the node gave; the row's own line names the node, so each stands alone after it.
        public static func reason(_ code: ReasonCode) -> String {
            switch code {
            case .couldNotReach: "このノードは、そのノードから答えを得られませんでした。"
            case .refused: "そのノードがエラーを返しました。"
            case .notServed: "そのノードは、どの版を持っているかを返しません。"
            case .badAnswer: "そのノードが返した答えは、使えませんでした。"
            case .notAsked: "このノードは、まだそのノードに問い合わせていません。"
            case .unknown: "理由は分かりません。"
            }
        }

        public enum Team {
            public static func applied(_ version: String) -> String { "動いています（版 \(version) を反映済み）" }
            public static let notSaid = "動いています（どの版を反映したかは、まだ返していません）"
            public static let notStarted = "動いていません: 起動しないか、応答しません"
            public static let notConfigured = "このノードに置かれていますが、動かす設定がありません"
        }
    }
}
