import Foundation

extension Ja {
    /// What a unit's plugins say on its pages, in the web's words (`web/src/i18n/ja/unitPlugins.ts`).
    public enum Plugins {
        /// What the owner calls them: the noun of a sentence that says one could not be read.
        public static let name = "プラグイン"

        /// A plugin attached to a unit above the one shown: where.
        public static func from(_ unit: String) -> String { "\(unit) に付いています" }

        // MARK: A unit's panel

        /// The first piece of the line under a panel's name.
        public static let kind = "プラグイン"
        /// In place of the answer of a panel that cannot be read for a reason this release does not know, and of the whole region when it could not be read.
        public static let unread = "読めません"

        /// Why the plugin a KPI takes its numbers from has none to give.
        public static func gap(_ gap: KpiCard.SourceGap) -> String {
            switch gap {
            case .unread: unread
            case .nothingToCount: "数える対象がありません"
            case .countedElsewhere: "別のノードで数えています"
            case .noTeamOrRepository: "付いているチームに、数える対象のエージェントのチームもリポジトリもありません"
            case .sharedRepository: "リポジトリを共有しているため、数えられません"
            }
        }

        /// Above the last good answer of a panel that cannot be read now.
        public static func stale(readAt: String) -> String { "\(readAt) に読んだ内容です。いまは読めません。" }
        public static let staleUndated = "前に読んだ内容です。いまは読めません。"

        /// In place of the answer of a panel that cannot be read: the node's reason.
        public static func unread(because failure: PanelRules.ReadFailure?) -> String {
            switch failure {
            case .timedOut: "読めません。プラグインが時間内に答えませんでした。"
            case .failed: "読めません。プラグインが読み取れませんでした。"
            case .badAnswer: "読めません。ノードがプラグインの答えを受け取りませんでした。"
            case .keyMissing: "読めません。プラグインが使う鍵が、ノードに設定されていません。"
            case .settingsChanged: "読めません。プラグインの設定項目が変わったため、付け直してください。"
            case nil: unread
            }
        }

        /// `守る決まり: a。b。` from the names of a panel's rules.
        public static func rulesLine(_ labels: [String]) -> String { "守る決まり: \(labels.joined(separator: "。"))。" }

        /// `1 時間ごと` from a read every 3,600 seconds: in the unit that says it exactly, whole days, then whole hours, then whole minutes, and seconds for the rest.
        public static func every(seconds: Int) -> String {
            if seconds % 86_400 == 0 { return "\(seconds / 86_400) 日ごと" }
            if seconds % 3_600 == 0 { return "\(seconds / 3_600) 時間ごと" }
            if seconds % 60 == 0 { return "\(seconds / 60) 分ごと" }
            return "\(seconds) 秒ごと"
        }

        /// The line under a panel's name, in pieces joined by a dot: what it is, what it reads, how often, and where it is attached when that is a unit above.
        public static func meta(reads: String, every: String, attachedTo unit: String?) -> String {
            ([kind, reads, every] + (unit.map { [from($0)] } ?? [])).joined(separator: " · ")
        }

        // MARK: Adding and taking off

        public static let add = "＋ プラグインを足す"
        public static let addTitle = "プラグインを足す"
        public static func addIn(_ unit: String) -> String { "\(unit) に付けます。下のチームにも出ます。" }
        public static func taken(_ name: String) -> String { "\(name)（付いています）" }
        public static let confirmAdd = "足す"
        public static let cancel = "やめる"
        public static let addFailed = "プラグインを足せませんでした。"
        public static let detach = "外す"
        public static let detachFailed = "プラグインを外せませんでした。"

        // MARK: Its settings, as the owner's mock words them

        public static let settings = "設定"
        public static func settingsTitle(_ name: String) -> String { "\(name)の設定" }
        public static let intervalLabel = "読む間隔"
        public static let onBrokenLabel = "決まりを守れないとき"
        public static let markOption = "組織の木で、チームに印を付ける"
        public static let notifyOption = "通知する"
        public static let requestOption = "インボックスにリクエストを出す"
        /// Under the switches, where the request is offered: who sees it and what they see.
        public static let requestNote = "リクエストはエージェントのチームのビューに入り、そのチームのエージェントと、そのビューを読むノードが見ます。見えるのは、組織のチームが決まりを守れていないことといつからかだけで、どの決まりかと数字は見えません。"
        public static let save = "保存する"
        public static let saveFailed = "プラグインの設定を保存できませんでした。"
        /// What was being done, then what happened.
        public static func failed(_ head: String, because tail: String) -> String { head + tail }

        // MARK: The rules on the 目標 tab

        public static let rulesTitle = "守る決まり"
        /// Under the title of a unit that has no KPI target: what it keeps to is the rules of its plugins.
        public static let rulesScope = "このチームの目標は、数字を伸ばすことではなく、プラグインの決まりを守り続けることです。"
        public static let kept = "守れています"
        public static let broken = "守れていません"
        public static let noLimit = "決めていません"
        public static let notRead = "読めていません"
        public static func now(_ value: String) -> String { "いま \(value)" }
        /// The limit of a maximum (`atMost`).
        public static func limit(_ value: String) -> String { "上限 \(value)" }
        /// The limit of a minimum (`atLeast`).
        public static func minimum(_ value: String) -> String { "下限 \(value)" }
        public static let noLimitGiven = "上限がありません"
        public static let noMinimumGiven = "下限がありません"
        /// The items that break a rule, as the mock draws them: the names under the rule, and at its right end how many there are.
        public static let beyondLabel = "守れていない:"
        public static let beyondSeparator = "、"
        public static func beyondCount(_ count: Int) -> String { "\(count) つ" }
        /// At the end of the names, when the node counts more than the names it gave.
        public static func beyondMore(_ count: Int) -> String { "ほか \(count) つ" }
        public static func count(_ value: String) -> String { "\(value) 件" }
        public static func percent(_ value: String) -> String { "\(value)%" }
        public static func seconds(_ value: String) -> String { "\(value) 秒" }

        /// A duration's units, as the web's evaluation says them.
        public static let minute = "分"
        public static let hour = "時間"
        public static let day = "日"

        // MARK: The mark in the org tree

        /// Said of the "!" beside a unit in the org tree: as a hint on the mark, and as its name.
        public static let markTitle = "プラグインの決まりを守れていません"
        public static let markLabel = "決まりを守れていません"
    }
}
