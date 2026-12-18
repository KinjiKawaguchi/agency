#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A person or an agent under a unit: their icon with the state dot the team's view gives them (none when it did not give one, and never idle in its place), their name,
/// and, for an agent the node says may be written to, the talk bubble. The row carries no role or affiliation tag: the head of a place is only its first row.
struct UnitMemberRow: View {
    let member: UnitMember
    let depth: Int
    /// The teams are still being read: a dot that is not there yet is a placeholder, not an absence.
    let isReadingStates: Bool
    /// Opens the member's page.
    let onOpen: () -> Void
    let onTalk: (TalkableAgent) -> Void

    var body: some View {
        HStack(spacing: 8) {
            Button(action: onOpen) {
                HStack(spacing: 8) {
                    icon
                    Text(member.member.label).font(.subheadline).lineLimit(2).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: Theme.minTarget)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(.isLink)
            if let agent = member.talk {
                TalkToButton(agentLabel: member.member.label) { onTalk(agent) }
            }
        }
        .padding(.leading, CGFloat(depth) * UnitTreeView.indent + Theme.rowInset + UnitTreeView.foldWidth)
        .padding(.trailing, Theme.rowInset)
        .frame(minHeight: Theme.minTarget)
    }

    @ViewBuilder
    private var icon: some View {
        switch member.member.kind {
        case .agent: marked(.agent)
        case .person: marked(.person)
        // A member of a kind this app does not know is named and has no icon: it is not taken for a person.
        case .unknown: Color.clear.frame(width: 20, height: 20)
        }
    }

    @ViewBuilder
    private func marked(_ name: IconName) -> some View {
        if let state = member.state {
            MarkedIcon(name: name, state: state.mark)
        } else if isReadingStates {
            Icon(name).overlay(alignment: .bottomTrailing) { StateMarkPlaceholder() }.accessibilityElement().accessibilityLabel(Ja.Icon.word(name))
        } else {
            Icon(name).accessibilityLabel(Ja.Icon.word(name))
        }
    }
}

/// Where a state dot will be, while the teams are read: a grey disc the dot's size.
struct StateMarkPlaceholder: View {
    var body: some View {
        Circle().fill(Color.primary.opacity(0.14)).frame(width: StateMark.diameter, height: StateMark.diameter)
            .offset(x: StateMark.diameter / 2 - 1, y: StateMark.diameter / 2 - 1)
            .accessibilityHidden(true)
    }
}

/// A unit of the tree: the button that folds it or opens it, and its name, which chooses it. From the fourth level on, its row says its level, since the steps no longer do.
struct UnitNodeRow: View {
    let unit: ChartUnit
    let depth: Int
    let hasChildren: Bool
    let isOpen: Bool
    let isSelected: Bool
    /// The node says a plugin of the unit keeps a rule it breaks: a small "!" beside the name, to see and not to press.
    var isMarked = false
    let onSelect: () -> Void
    let onToggleFold: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            fold
            Button(action: onSelect) {
                HStack(spacing: 8) {
                    Text(unit.label).font(.body.weight(.semibold)).lineLimit(2).multilineTextAlignment(.leading)
                    if isMarked { RuleMark() }
                    if depth >= UnitLayout.saysLevelFrom {
                        Text(Ja.OrgUnits.level(depth + 1)).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isSelected ? .isSelected : [])
        }
        .padding(.leading, CGFloat(depth) * UnitTreeView.indent)
        .card(selected: isSelected)
    }

    @ViewBuilder
    private var fold: some View {
        if hasChildren {
            Button(action: onToggleFold) {
                Text(isOpen ? "▾" : "▸").font(.body).foregroundStyle(.secondary).frame(width: UnitTreeView.foldWidth, height: Theme.minTarget)
                    // The touch grows to 44 points leftwards, into the empty indent, and not rightwards into the name that opens the unit.
                    .contentShape(ReachLeft(by: Self.foldReach))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isOpen ? Ja.OrgUnits.fold(unit.label) : Ja.OrgUnits.unfold(unit.label))
            .accessibilityAddTraits(.isButton)
        } else {
            Color.clear.frame(width: UnitTreeView.foldWidth, height: Theme.minTarget)
        }
    }

    /// How far the fold's touch reaches left of its mark, so that it is `Theme.minTarget` wide.
    private static let foldReach = Theme.minTarget - UnitTreeView.foldWidth
}

/// The area of a touch that is the view's own and [by] points more to its left: the layout does not change, so the room there stays empty and nothing beside it is covered.
struct ReachLeft: Shape {
    let by: CGFloat

    func path(in rect: CGRect) -> Path {
        Path(CGRect(x: rect.minX - by, y: rect.minY, width: rect.width + by, height: rect.height))
    }
}

/// The row that shows the next children of a unit that has many.
struct UnitMoreRow: View {
    let depth: Int
    let rest: Int
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(Ja.OrgUnits.showMore(min(UnitLayout.page, rest), rest: rest)).font(.subheadline).foregroundStyle(Color.accentColor).frame(minHeight: 44)
        }
        .buttonStyle(.plain)
        .padding(.leading, CGFloat(depth) * UnitTreeView.indent + Theme.rowInset + UnitTreeView.foldWidth)
    }
}

/// The mark beside a unit whose plugin breaks a rule it keeps: a small amber square with "!". It opens nothing; the words are for those who cannot see it.
struct RuleMark: View {
    @ScaledMetric(relativeTo: .caption) private var side: CGFloat = 18

    var body: some View {
        Text("!").font(.caption.weight(.bold)).foregroundStyle(.white)
            .frame(width: side, height: side)
            .background(Theme.warning, in: RoundedRectangle(cornerRadius: Theme.rowCorner))
            .help(Ja.Plugins.markTitle)
            .accessibilityElement()
            .accessibilityLabel(Ja.Plugins.markLabel)
    }
}
#endif
