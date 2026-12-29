import AgencyAPI
import AgencyProtocol
import Foundation

/// One reading of a KPI around the day an epic shipped, in plain words. Every state says what it says and no more: a
/// number is given only when the node gave one (`ready`), the others say what is missing, and none says that the work
/// moved the number.
public struct ReadingLine: Equatable, Identifiable, Sendable {
    public let id: String
    /// The id of the team whose plan has the aim.
    public let teamID: String
    /// The epic's title, or its reference when its team's view no longer lists it.
    public let epic: String
    /// The epic's reference, which the readings that cannot be told apart from this one name it by.
    public let epicRef: String
    public let kpi: String
    /// The line under the epic: the aim, and the day the work shipped when the answer has one.
    public let aim: String
    /// What the reading says, whatever its state.
    public let headline: String
    /// With `ready`: how the number moved from before the work shipped to after.
    public let movement: Movement?
    /// With `ready`: what the movement says, as the web's row has it: the direction, the change, the node's share of the baseline as a whole percent, and whether it is the better way.
    public let movementText: String?
    /// With `ready`: the line that says the movement is not a cause.
    public let note: String?
    /// With `ready`: the references of the other epics whose effects cannot be told apart from this one's.
    public let overlapping: [String]

    /// With `ready`: the line that names the epics that cannot be told apart from this one by their titles, `titleOf` giving a reference's title; `nil` when there are none.
    public func overlap(titleOf: (String) -> String) -> String? {
        overlapping.isEmpty ? nil : Ja.Outcomes.overlap(overlapping.map(titleOf))
    }

    /// - Parameter today: the day the node made the readings, which a day in the same year is written without its year.
    public init(reading: AimReading, kpi: Kpi?, today: String? = nil) {
        id = "\(reading.team)/\(reading.epic)/\(reading.kpi)"
        teamID = reading.team
        epic = reading.epicTitle ?? reading.epic
        epicRef = reading.epic
        self.kpi = kpi?.label ?? NodeLabel.shown(reading.kpi)
        let aimed = Ja.Outcomes.Readings.aimedAt(self.kpi)
        aim = reading.shippedOn.map { "\(aimed) · \(Ja.Outcomes.Readings.shipped(OutcomeFormat.day($0, relativeTo: today)))" } ?? aimed
        let said = Self.say(reading, kpi: kpi, today: today)
        headline = said.headline
        movement = said.movement
        movementText = said.movement.map { Self.movementText($0, changeRatio: reading.changeRatio) }
        note = said.note
        overlapping = said.overlapping
    }

    /// "上がった +5ポイント (+13%)良い方", and "変わらず 0ポイント" when nothing moved (the web writes the zero change too): the share is the node's `changeRatio` as a whole percent with its sign, none when it is written as 0% (`0%`), and nothing when the answer has none.
    static func movementText(_ moved: Movement, changeRatio: Double?) -> String {
        let word = switch moved.direction {
        case .rose: Ja.Outcomes.rose
        case .fell: Ja.Outcomes.fell
        case .unchanged: Ja.Outcomes.unchanged
        }
        let share = changeRatio.map { ratio -> String in
            let shown = OutcomeFormat.wholePercent(abs(ratio) * 100)
            return " (\(shown == OutcomeFormat.wholePercent(0) ? "" : ratio > 0 ? "+" : "\u{2212}")\(shown))"
        } ?? ""
        let quality: String = switch moved.tone {
        case .better: Ja.Outcomes.whole(Ja.Outcomes.better)
        case .worse: Ja.Outcomes.whole(Ja.Outcomes.worse)
        case .neutral: ""
        }
        return "\(word) \(moved.change)\(share)\(quality)"
    }

    private struct Said {
        var headline: String
        var movement: Movement?
        var note: String?
        var overlapping: [String] = []

        init(_ headline: String) { self.headline = headline }
    }

    private static func say(_ reading: AimReading, kpi: Kpi?, today: String?) -> Said {
        switch reading.state {
        case .ready: ready(reading, kpi: kpi, today: today)
        case .notShipped: Said(Ja.Outcomes.notShipped)
        case .shipDateUnknown: Said(Ja.Outcomes.shipDateUnknown)
        case .noFollowUp: Said(Ja.Outcomes.noFollowUp(windowDays: AimReading.windowDays))
        case .noBaseline: Said(reading.shippedOn.map { Ja.Outcomes.noBaseline(day: OutcomeFormat.day($0, relativeTo: today), windowDays: AimReading.windowDays) } ?? Ja.Outcomes.unreadable)
        case .tooEarly: Said(reading.readableFrom.map { Ja.Outcomes.tooEarly(readableFrom: OutcomeFormat.day($0, relativeTo: today), settleDays: AimReading.settleDays) } ?? Ja.Outcomes.unreadable)
        case .tooFew:
            if let points = reading.points, let needs = reading.needs { Said(Ja.Outcomes.tooFew(points: points, needs: needs)) } else { Said(Ja.Outcomes.unreadable) }
        case .unknown: Said(Ja.Outcomes.unreadable)
        }
    }

    /// A `ready` reading has both numbers; one that does not is not one this app can draw, and claims nothing.
    private static func ready(_ reading: AimReading, kpi: Kpi?, today: String?) -> Said {
        guard let before = reading.before, let after = reading.after else { return Said(Ja.Outcomes.unreadable) }
        let unit = kpi?.unit ?? .unknown("")
        let moved = Movement(from: before.value, to: after.value, unit: unit, goodWhen: kpi?.goodWhen ?? .unknown(""))
        var said = Said(Ja.Outcomes.ready(
            before: OutcomeFormat.value(before.value, unit: unit), beforeDay: OutcomeFormat.day(before.date, relativeTo: today),
            after: OutcomeFormat.value(after.value, unit: unit), afterDay: OutcomeFormat.day(after.date, relativeTo: today)
        ))
        said.movement = moved
        said.note = Ja.Outcomes.correlation
        said.overlapping = reading.overlapping
        return said
    }
}
