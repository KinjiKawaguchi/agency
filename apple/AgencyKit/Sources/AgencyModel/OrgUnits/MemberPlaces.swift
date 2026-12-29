import AgencyAPI
import Foundation

/// One unit a member is in, as the page of the member says it: its name and what they are there (`web/src/pages/org-chart/ui/person/PersonPage.tsx`, `Places`).
public struct MemberPlace: Equatable, Sendable, Identifiable {
    public let unit: String
    public let label: String
    /// Their main unit or one they also serve, said only where they are in more than one, and that they head it, in the web's words.
    public let tags: [String]

    public var id: String { unit }

    /// The tags as one line.
    public var tagLine: String { tags.joined(separator: " · ") }
}

/// The units a member is in: the one they sit in and the ones they head, in the order the chart lists the units.
public enum MemberPlaces {
    public static func of(_ member: ChartMember, in chart: OrgChartAnswer) -> [MemberPlace] {
        let units = chart.units.filter { $0.id == member.unit || member.heads.contains($0.id) }
        return units.map { unit in
            let place = units.count > 1 ? [unit.id == member.unit ? Ja.UnitPerson.Where.main : Ja.UnitPerson.Where.also] : []
            let head = unit.head == member.id ? [Ja.UnitPerson.Where.head] : []
            return MemberPlace(unit: unit.id, label: unit.label, tags: place + head)
        }
    }
}
