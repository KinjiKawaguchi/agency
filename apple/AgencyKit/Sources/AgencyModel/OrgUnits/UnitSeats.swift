import AgencyAPI
import Foundation

/// The seats of the chart: places that have a name and that no one has taken yet. They are no members, so they are grouped and counted apart from the people and agents.
public enum UnitSeats {
    /// The seats of every place, by place (a unit's id, or `UnitMembers.orgPlace` for one placed in no unit), in the order the chart gave. No place has any where the node
    /// does not say the seats.
    public static func all(in chart: OrgChartAnswer) -> [String: [ChartSeat]] {
        Dictionary(grouping: chart.seats ?? [], by: place(of:))
    }

    /// How many seats the org has, to say beside the count of members; `nil` where there is nothing to say: the node does not say the seats, or the org has none.
    public static func count(in chart: OrgChartAnswer) -> Int? {
        guard let seats = chart.seats, !seats.isEmpty else { return nil }
        return seats.count
    }

    /// The place whose rows a seat is among.
    public static func place(of seat: ChartSeat) -> String { seat.unit ?? UnitMembers.orgPlace }
}
