#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

extension UnitMember.State {
    /// The mark that tells it: working a filled dot, idle a ring, away a dashed ring.
    var mark: StateMarkName {
        switch self {
        case .working: .working
        case .idle: .idle
        case .away: .away
        }
    }
}

/// A person or an agent under a unit: their icon with the state dot the team's view gives them (none when it did not give one, and never idle in its place), their name,
/// 「責任者」 when they head the place and 「兼務」 when they are drawn here only because they head it, and, for an agent the node says may be written to, the talk bubble.
struct UnitMemberRow: View {
    let member: UnitMember
    let depth: Int
    /// The teams are still being read: a dot that is not there yet is a placeholder, not an absence.
    let isReadingStates: Bool
    let onTalk: (TalkableAgent) -> Void

    var body: some View {
        HStack(spacing: 8) {
            icon
            Text(member.member.label).font(.subheadline).lineLimit(2).fixedSize(horizontal: false, vertical: true)
            if member.isLead { Tag(text: Ja.OrgUnits.head) }
            if member.isCopy { Tag(text: Ja.OrgUnits.also, color: .secondary) }
            Spacer(minLength: 0)
            if let agent = member.talk {
                IconButton(name: .chat) { onTalk(agent) }
                    .accessibilityLabel(Ja.Talk.talkToAgent(member.member.label))
            }
        }
        .padding(.leading, CGFloat(depth) * UnitTreeView.indent + Theme.rowInset + UnitTreeView.foldWidth)
        .padding(.trailing, Theme.rowInset)
        .frame(minHeight: 36)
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
            Icon(name).accessibilityHidden(false).accessibilityLabel(Ja.Icon.word(name))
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
    let onSelect: () -> Void
    let onToggleFold: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            fold
            Button(action: onSelect) {
                HStack(spacing: 8) {
                    Text(unit.label).font(.body.weight(.semibold)).lineLimit(2).multilineTextAlignment(.leading)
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
                Text(isOpen ? "▾" : "▸").font(.body).foregroundStyle(.secondary).frame(width: UnitTreeView.foldWidth, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isOpen ? Ja.OrgUnits.fold(unit.label) : Ja.OrgUnits.unfold(unit.label))
            .accessibilityAddTraits(.isButton)
        } else {
            Color.clear.frame(width: UnitTreeView.foldWidth, height: 44)
        }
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
#endif
