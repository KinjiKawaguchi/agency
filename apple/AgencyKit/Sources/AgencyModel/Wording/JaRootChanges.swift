import Foundation

extension Ja {
    /// The changes others asked the root key to sign, which wait for its owner (the same words as the web's).
    public enum RootChanges {
        /// What the command is run for, and the sentence around it.
        public static let signTogetherBefore = "まとめて署名するには、組織の鍵のノードで "
        public static let signTogetherAfter = " を実行してください。"

        public static func title(count: Int) -> String { "組織の鍵の署名を待っている変更が \(count) 件あります。" }
        public static func item(_ what: String, org: String, when: String) -> String { "\(what)（\(org)、\(when)にリクエスト）" }
        /// For a request whose time the node wrote in a form that cannot be read.
        public static func itemWithoutTime(_ what: String, org: String) -> String { "\(what)（\(org)）" }

        public static func addMember(label: String, member: String) -> String { "組織のメンバー \(label)（\(member)）の追加" }
        public static func addDevice(label: String, member: String) -> String { "\(member) のブラウザやアプリ「\(label)」の登録" }
        public static func removeDevice(device: String, member: String) -> String { "\(member) のブラウザやアプリ \(device) の登録解除" }
        public static func renameDevice(device: String, label: String, member: String) -> String { "\(member) のブラウザやアプリ \(device) の名前を「\(label)」に変える" }

        // The kinds beyond the four above, from the owner's table (the answer to agency#3829): the same words as the web's. A name is said as the org's definition gives it, or its id.
        public static func claimSeat(seat: String, label: String) -> String { "まだ参加していない人 \(seat) を、組織のメンバーにする（ブラウザやアプリ「\(label)」で参加）" }
        public static func setAim(team: String, epic: String, kpi: String) -> String { "チーム「\(team)」の方針で、プロジェクト「\(epic)」の狙いを KPI「\(kpi)」にする" }
        public static func changeAim(team: String, epic: String, from: String, to: String) -> String {
            "チーム「\(team)」の方針で、プロジェクト「\(epic)」の狙いを KPI「\(from)」から KPI「\(to)」に変える"
        }
        public static func clearAim(team: String, epic: String, kpi: String) -> String { "チーム「\(team)」の方針から、プロジェクト「\(epic)」の KPI「\(kpi)」への狙いを外す" }
        public static func setTarget(unit: String, kpi: String, value: String, by: String) -> String { "チーム「\(unit)」の KPI「\(kpi)」の目標を、\(by) までに \(value) にする" }
        public static func changeTarget(unit: String, kpi: String, currentValue: String, currentBy: String, value: String, by: String) -> String {
            "チーム「\(unit)」の KPI「\(kpi)」の目標を、\(currentBy) までに \(currentValue) から、\(by) までに \(value) に変える"
        }
        public static func clearTarget(unit: String, kpi: String) -> String { "チーム「\(unit)」から、KPI「\(kpi)」の目標を外す" }
        public static func setUnitBudget(unit: String, usd: Int) -> String { "チーム「\(unit)」の週次予算を \(usd) 米ドルにする" }
        public static func changeUnitBudget(unit: String, from: Int, to: Int) -> String { "チーム「\(unit)」の週次予算を、\(from) 米ドルから \(to) 米ドルに変える" }
        public static func clearUnitBudget(unit: String, usd: Int) -> String { "チーム「\(unit)」の週次予算（\(usd) 米ドル）を取り除く" }
        public static func addKpi(kpi: String, unit: String, better: String) -> String { "組織の KPI「\(kpi)」を足す（単位: \(unit)、\(better)）" }
        /// What a new KPI is measured in and which way is better, as its sentence says them.
        public static let kpiPercent = "%"
        public static let kpiCount = "件"
        public static let kpiRatio = "倍"
        public static let kpiSeconds = "秒"
        public static let kpiUSD = "ドル"
        public static let kpiHigher = "高いほどよい"
        public static let kpiLower = "低いほどよい"
        public static func talkWithBrowsers(team: String) -> String { "チーム「\(team)」のエージェントに、鍵をハードウェアに置くアプリに加えて、ブラウザからも書けるようにする" }
        public static func talkWithHardwareOnly(team: String) -> String { "チーム「\(team)」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする" }
        /// The frame of a unit's change an agent signed; the node's own English lines (`changes`) follow it, unchanged.
        public static func unitChange(agent: String, unit: String, changes: [String]) -> String {
            "エージェント \(agent) がチーム「\(unit)」で変えた内容への署名: \(changes.joined(separator: "; "))"
        }

        /// Said on a device's request once this device approved it and the root's node holds the change.
        public static func approvedHere(command: String) -> String {
            "ここでは承認しました。組織の鍵のノードが署名すると有効になります。そのノードで \(command) を実行してください。"
        }
    }
}
