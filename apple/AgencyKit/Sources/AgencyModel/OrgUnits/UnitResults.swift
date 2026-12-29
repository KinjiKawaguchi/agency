import AgencyAPI
import Foundation

/// What the results tab of a unit's page draws (`web/src/pages/org-chart/ui/tabs/results`): the org's KPI numbers over the last 90 days. The node has no numbers of a unit's own, so every
/// unit's tab shows the org's, and a number is entered on the outcomes page, not here.
public enum UnitResults {
    /// What the tab's frame holds.
    public enum Body: Equatable, Sendable {
        /// The first read is awaited: the heading and its sentence stay and only the values are bars.
        case loading
        /// The node answered and the org has no KPI: no heading, the empty state.
        case empty
        case kpis([Row])
        /// The read failed. The numbers read before are not shown (the web's failed refresh shows none): the sentence of the failure and a way to read again.
        case failed(String)
        /// The Access sign-in has ended.
        case signInEnded
    }

    /// One KPI.
    public struct Row: Equatable, Identifiable, Sendable {
        public enum Figure: Equatable, Sendable {
            /// A number of the period and the line that says the day it was entered.
            case latest(value: String, entered: String)
            /// No number has ever been entered: said without a number, never a 0.
            case never
            /// None in the period, and one before it: the line that says its value and day.
            case older(lastNumber: String)
        }

        public struct Listed: Equatable, Sendable {
            public let day: String
            public let value: String
        }

        public enum Trend: Equatable, Sendable {
            case none
            /// Numbers that are all zero or above, over the days of the period; a day with no number has no spot.
            case chart(TrendLayout)
            /// A series with a negative number: a list by day, which a chart with a zero floor would cut.
            case list([Listed])
        }

        /// How the latest number moved from the one before the period, in the web's words: the sentence, and, when the KPI says which way is better, whether this is it (the word says it as
        /// the colour does).
        public struct Move: Equatable, Sendable {
            public let sentence: String
            public let tone: Movement.Tone
            /// 良い方 or 悪い方; none when the KPI does not say which way is better, or the number did not move.
            public let toneWord: String?
        }

        public let id: String
        public let label: String
        /// "Higher is better" or "lower is better", when the node says; nothing otherwise.
        public let betterWhen: String?
        /// Why the plugin the number comes from has none to give, in the words of a plugin's panel; nothing otherwise.
        public let sourceGap: String?
        public let figure: Figure
        public let move: Move?
        public let trend: Trend

        public init(card: KpiCard, from: String, until: String) {
            id = card.id
            label = card.label
            betterWhen = switch card.kpi.goodWhen {
            case .higher: Ja.Outcomes.higher
            case .lower: Ja.Outcomes.lower
            case .unknown: nil
            }
            sourceGap = card.sourceGap.map { "\(Ja.Plugins.kind): \(Ja.Plugins.gap($0))" }
            move = Self.move(of: card, until: until)
            figure = switch card.figure {
            case .latest(let text, let day): .latest(value: text, entered: Ja.Outcomes.lastEntered(day))
            case .older(let text, let day): .older(lastNumber: Ja.Outcomes.lastNumber(text, day: day))
            case .none: .never
            }
            trend = Self.trend(of: card, from: from, until: until)
        }

        private static func move(of card: KpiCard, until: String) -> Move? {
            guard let movement = card.movement, let baseline = card.baseline else { return nil }
            let base = OutcomeFormat.value(baseline.value, unit: card.unit)
            let day = OutcomeFormat.day(baseline.day, relativeTo: until)
            let direction = switch movement.direction {
            case .rose: Ja.Outcomes.rose
            case .fell: Ja.Outcomes.fell
            case .unchanged: Ja.Outcomes.unchanged
            }
            let sentence = movement.direction == .unchanged
                ? Ja.Outcomes.movementSame(base: base, day: day)
                : Ja.Outcomes.movementFrom(direction, size: movement.size, base: base, day: day)
            let toneWord: String? = switch movement.tone {
            case .better: Ja.Outcomes.better
            case .worse: Ja.Outcomes.worse
            case .neutral: nil
            }
            return Move(sentence: sentence, tone: movement.tone, toneWord: toneWord)
        }

        private static func trend(of card: KpiCard, from: String, until: String) -> Trend {
            guard !card.points.isEmpty else { return .none }
            if card.points.contains(where: { $0.value < 0 }) {
                return .list(card.points.map { Listed(day: OutcomeFormat.day($0.day, relativeTo: until), value: OutcomeFormat.value($0.value, unit: card.unit)) })
            }
            return .chart(TrendLayout(points: card.points, from: from, until: until, isFromZero: true))
        }
    }

    /// What the frame holds, from what the owner's read has said of the org.
    public static func body(of org: OrgOutcomes?, failureReason: String?, needsSignIn: Bool) -> Body {
        if needsSignIn { return .signInEnded }
        if let failureReason { return .failed(failureReason) }
        guard let org else { return .loading }
        guard !org.cards.isEmpty else { return .empty }
        return .kpis(org.cards.map { Row(card: $0, from: org.from, until: org.until) })
    }

    /// Whether the viewer has the tab: the numbers are the owner's alone, so an org the node refused takes the tab away and nothing says why. A read that failed is not a refusal (the
    /// tab stays and says what is the matter), and one that has not answered holds the place.
    public static func access(hasOrg: Bool, failureReason: String?, needsSignIn: Bool, hasAnswered: Bool) -> TabAccess {
        if hasOrg { return .available }
        if needsSignIn { return .unknown }
        if failureReason != nil { return .unknown }
        return hasAnswered ? .none : .loading
    }
}

extension OutcomesStore {
    /// The tab's frame for `org`.
    public func unitResults(of org: String) -> UnitResults.Body {
        UnitResults.body(of: orgs.first { $0.id == org }, failureReason: failureReason, needsSignIn: needsSignIn)
    }

    /// Whether `org`'s results tab is offered.
    public func resultsAccess(of org: String) -> TabAccess {
        UnitResults.access(hasOrg: orgs.contains { $0.id == org }, failureReason: failureReason, needsSignIn: needsSignIn, hasAnswered: hasRead)
    }
}
