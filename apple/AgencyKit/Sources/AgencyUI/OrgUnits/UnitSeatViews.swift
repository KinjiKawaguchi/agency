#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A seat no one has taken yet, under its unit: a dashed circle where a person's icon stands, and the seat's name. It opens nothing, and what the circle means is its tooltip and
/// what the screen reader says, never words on the row.
struct UnitSeatRow: View {
    let seat: ChartSeat
    let depth: Int

    var body: some View {
        HStack(spacing: 8) {
            SeatCircle(diameter: 20)
            Text(seat.label).font(.subheadline).foregroundStyle(.secondary).lineLimit(2).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
        }
        // Before the tooltip, so that the long press has a target of the row's height and not only of the circle's.
        .frame(minHeight: Theme.minTarget)
        .tooltip(Ja.OrgUnits.notJoined)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.OrgUnits.seatLabel(seat.label))
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, CGFloat(depth) * UnitTreeView.indent + Theme.rowInset + UnitTreeView.foldWidth)
        .padding(.trailing, Theme.rowInset)
    }
}

/// How many seats the org has, beside the count of units and members: the dashed circle and the number.
struct SeatCount: View {
    let count: Int

    var body: some View {
        HStack(spacing: 4) {
            SeatCircle(diameter: 14)
            Text(JaFormat.integer(count)).monospacedDigit()
        }
        .tooltip(Ja.OrgUnits.notJoined)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.OrgUnits.seatsCount(count))
    }
}

/// The mark of a seat: an empty circle with a dashed edge.
struct SeatCircle: View {
    let diameter: CGFloat

    var body: some View {
        Circle().strokeBorder(Color.secondary, style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
            .frame(width: diameter, height: diameter)
            .accessibilityHidden(true)
    }
}
#endif
