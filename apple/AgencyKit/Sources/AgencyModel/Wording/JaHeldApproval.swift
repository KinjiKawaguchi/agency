import AgencyAPI
import AgencyProtocol
import Foundation

extension Ja {
    /// Approving a change that waits for the root key's signature, from this app (docs/glossary.md, "Approve a held change").
    public enum HeldApproval {
        public static let approve = "ここで承認する"
        public static let offer = "このアプリで、この変更を承認できます。このアプリがこの変更だけの承認に署名し、組織の鍵を持つノードが組織の鍵で変更に署名します。"
        public static let reading = "組織の鍵を持つノードから、変更を読んでいます…"
        public static let title = "この変更を承認する"
        public static let lead = "組織の鍵を持つノードが持っているとおりの、この変更を承認します:"
        public static let life = "承認は 1 回だけ、10 分以内に使われます。先に別の変更が署名されると、この承認は使われません。"
        public static let confirm = "承認する"
        public static let sending = "承認しています…"
        public static let cancel = "キャンセル"
        public static let close = "閉じる"
        public static let retry = "もう一度試す"
        public static let needsHardware = "この変更の承認には、鍵をハードウェアに置くブラウザやアプリが必要です。この組織では、このアプリはそう登録されていません。"
        public static let notHeld = "組織の鍵を持つノードは承認を受け付けませんでした。先に別の変更が署名されたか、承認の期限が切れています。"
        public static let org = "組織"
        public static let kind = "変更"

        public static func signed(version: Int, org: String) -> String { "組織の鍵を持つノードが、変更を \(org) のバージョン \(version) として署名しました。" }
        public static func faceIDReason(_ kind: HeldChange.Kind) -> String { "組織の変更を承認する: \(name(of: kind))" }

        public static func name(of field: HeldChange.Field) -> String {
            switch field {
            case .member: "メンバー"
            case .label: "名前"
            case .device: "ブラウザやアプリ"
            case .key: "鍵"
            case .keyCustody: "鍵の保管場所"
            case .team: "エージェントのチーム"
            case .epic: "プロジェクト"
            case .kpi: "KPI"
            case .replaces: "置き換える KPI"
            case .unit: "チーム"
            case .value: "値"
            case .by: "期日"
            case .weeklyBudgetUsd: "週次予算（米ドル）"
            case .custody: "エージェントに書けるブラウザやアプリ"
            }
        }

        public static func name(of kind: HeldChange.Kind) -> String {
            switch kind {
            case .addMember: "メンバーの追加"
            case .addDevice: "ブラウザやアプリの登録"
            case .removeDevice: "ブラウザやアプリの登録解除"
            case .renameDevice: "ブラウザやアプリの名前の変更"
            case .claimSeat: "まだ参加していない人をメンバーにする"
            case .setAim: "狙いを決める"
            case .clearAim: "狙いを外す"
            case .setTarget: "目標を決める"
            case .clearTarget: "目標を外す"
            case .setUnitBudget: "チームの週次予算を決める"
            case .clearUnitBudget: "チームの週次予算を取り除く"
            case .setTalkCustody: "チームのエージェントに書けるブラウザやアプリ"
            }
        }

        /// Where a key is kept, by the protocol's word; the terms are refused with any other word (`HeldChange.custody`).
        public static func custody(_ word: String) -> String {
            switch Custody(rawValue: word) {
            case .hardware: "ハードウェア"
            case .browser: "ブラウザ"
            case .file: "ファイル"
            case .unknown, nil: NodeLabel.shown(word)
            }
        }
    }
}
