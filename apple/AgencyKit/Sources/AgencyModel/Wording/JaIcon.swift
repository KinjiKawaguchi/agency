import Foundation

extension Ja {
    /// The word of each icon: what the pointer shows over it and what VoiceOver reads (the icon sheet's `<title>`, which the web says too). It is never on the screen as text.
    public enum Icon {
        public static func word(_ name: IconName) -> String {
            switch name {
            case .search: "検索"
            case .filter: "絞り込み"
            case .sort: "並べ替え"
            case .add: "追加"
            case .close: "閉じる"
            case .back: "戻る"
            case .open: "開く"
            case .more: "そのほか"
            case .send: "送る"
            case .mic: "声で入力"
            case .chat: "話しかける"
            case .inbox: "インボックス"
            case .org: "組織"
            case .orgChart: "組織図"
            case .settings: "設定"
            case .edit: "編集"
            case .remove: "外す"
            case .refresh: "読み直す"
            case .copy: "コピー"
            case .link: "別の画面で開く"
            case .bell: "通知"
            case .check: "済み"
            case .lock: "止めた返信"
            case .person: "人"
            case .agent: "エージェント"
            case .clock: "待っている"
            case .plug: "プラグイン"
            case .key: "エージェントの鍵"
            case .keyRevoked: "エージェントの鍵（取り消し済み）"
            case .dock: "横に固定"
            case .float: "浮かせる"
            case .minimize: "小さくする"
            case .up: "上へ"
            case .display: "表示"
            case .devices: "ブラウザとアプリ"
            case .home: "ホームノード"
            case .people: "メンバー"
            case .history: "変更履歴"
            case .shield: "リカバリーキー"
            case .info: "説明"
            case .leave: "サインアウト"
            case .code: "開発者"
            case .latency: "レイテンシ"
            case .personAdd: "招待"
            case .personCheck: "参加承認"
            case .joined: "参加済み"
            case .mail: "メール未設定"
            case .notJoined: "未参加"
            case .outside: "外部"
            case .reply: "返信が必要"
            case .sign: "署名が必要"
            case .standIn: "代理回答"
            case .handled: "対応済み"
            case .newest: "新しい順"
            case .head: "責任者"
            case .activity: "状態"
            case .tasks: "タスク"
            case .target: "目標"
            case .budget: "予算"
            case .results: "成果"
            case .timeline: "タイムライン"
            case .whole: "全画面"
            case .unwhole: "元の大きさ"
            case .point: "コメントモード"
            case .seal: "決める"
            case .comment: "コメントする"
            case .resend: "再送信"
            case .discard: "破棄"
            }
        }

        /// The word of a state mark: said on a person's or an agent's own screen, never in a list or a tree.
        public static func word(_ mark: StateMarkName) -> String {
            switch mark {
            case .working: "作業中"
            case .idle: "待機中"
            case .away: "起動していません"
            }
        }
    }
}
