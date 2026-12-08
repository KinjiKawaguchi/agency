import AgencyAPI
import Foundation

extension Ja {
    /// A funding source and its usage windows, from the web client's Japanese (`costs` in `ja/costs.ts`).
    public enum Funding {
        public static let unknownUsage = "この契約の使用状況は読み取れませんでした。"

        public static func kind(_ kind: AgencyAPI.Funding.Kind) -> String {
            switch kind {
            case .subscription: "サブスクリプション"
            case .apiKey: "API キー"
            case .unknown: "ほかの資金源"
            }
        }

        public static func window(_ name: UsageWindow.Name) -> String {
            switch name {
            case .sevenDay: "週の枠"
            case .fiveHour: "5 時間の枠"
            case .unknown: "ほかの枠"
            }
        }

        public static func status(_ status: WindowStatus) -> String {
            switch status {
            case .waste: "余りそう"
            case .ok: "順調"
            case .overrun: "足りなくなりそう"
            }
        }

        public static func verdict(_ status: WindowStatus) -> String {
            switch status {
            case .waste: "このペースでは、リセットまでに使い切れません。重い仕事をここに寄せられます。"
            case .ok: "このペースなら、リセットのころに使い切ります。"
            case .overrun: "リセットの前に上限に届き、届くとこの契約のエージェントはすべて止まります。"
            }
        }

        public static func reachesThreshold(_ percent: String, _ time: String) -> String { "\(time) に \(percent) の見込み" }
        public static let reachesThresholdTitle = "このペースでしきい値に届く時刻"
        public static let limitTitle = "このペースで枠を使い切る時刻"
        public static func expected(_ percent: String) -> String { "リセットまで約 \(percent)" }
        public static let expectedTitle = "リセットまでの見込み"
        public static let noPace = "ペースはまだありません"
        public static let noPaceTitle = "読み取りが足りないため、ペースはまだ出せません"
        public static func over(_ percent: String) -> String { "\(percent) を超えています" }
        public static func resets(_ when: String) -> String { "リセット \(when)" }
        public static func resetsIn(_ when: String, _ left: String) -> String { "リセット \(when)（あと \(left)）" }
        public static func same(_ source: String, _ node: String) -> String { "\(node) の \(source) と同じ" }
        public static let sameTitle = "ノードの申告で、確かめられません"

        public static func notStarted(_ window: String) -> String { "\(window)はまだ始まっていません。" }
        public static func stale(_ window: String) -> String { "\(window): 最後の読み取りがリセットより前のため、見込みはまだありません。" }
        public static let noForecast = "ノードは、この枠の見込みをまだ答えていません。"

        /// The sentences under a projected window, one after the other: Japanese sentences join with no space.
        public static func forecastText(reset: String, hit: String?, verdict: String) -> String {
            [reset, hit, verdict].compactMap { $0 }.joined()
        }

        /// What a window the node gave no forecast of says under its use: when it resets, then that there is no forecast.
        public static func noForecastText(resetsAt: Date, now: Date) -> String {
            "\(resetsIn(JaFormat.dateTime(resetsAt), JaFormat.remaining(until: resetsAt, now: now)))。\(noForecast)"
        }
        public static func left(_ percent: String) -> String { "残り \(percent)" }
        public static func readAt(_ when: String) -> String { "\(when) に読み取り" }
        public static func hitLine(_ when: String) -> String { "\(when) ごろに上限に届きます。" }

        public static func barLabel(_ window: String, used: String, projected: String) -> String {
            "\(window): \(used) 使用、リセット時に約 \(projected)"
        }

        public static func resetLine(_ when: String, relative: String, projected: String) -> String {
            "リセットは \(when)（\(relative)）。このペースなら、そのとき約 \(projected) です。"
        }

        /// The one fact of the pace as a sentence, with the hint that says what it means; `nil` for a window that is full.
        public static func pace(_ pace: SubscriptionCard.Pace) -> (text: String, hint: String)? {
            switch pace {
            case .over(let threshold): (over(JaFormat.percent(Double(threshold))), reachesThresholdTitle)
            case .reachesThreshold(let percent, let at): (reachesThreshold(JaFormat.percent(Double(percent)), JaFormat.dateTime(at)), reachesThresholdTitle)
            case .reachesLimit(let at): (reachesThreshold(JaFormat.percent(100), JaFormat.dateTime(at)), limitTitle)
            case .expected(let percent): (expected(JaFormat.percent(percent)), expectedTitle)
            case .noPace: (noPace, noPaceTitle)
            case .none: nil
            }
        }
    }
}
