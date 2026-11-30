#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The inbox: how many requests wait and how many members are waiting for the owner, a choice of kind, and the requests in groups the
/// owner can fold. The content only: the screen around it adds navigation, pull to reload and the banners.
struct InboxPile: View {
    let items: [DeskItem]
    let signatures: [RootChangeNotice.Item]
    let situation: Situation
    let now: Date
    var groups = InboxKindGroups.standard
    /// Draws the cards without links, for renderings made outside a navigation stack.
    var isStatic = false
    @State private var filter: InboxFilter
    @State private var folds: InboxFolds

    init(
        items: [DeskItem], signatures: [RootChangeNotice.Item] = [], situation: Situation, now: Date, groups: [InboxKindGroup] = InboxKindGroups.standard,
        filter: InboxFilter = .all, folds: InboxFolds = InboxFolds(), isStatic: Bool = false
    ) {
        self.items = items
        self.signatures = signatures
        self.situation = situation
        self.now = now
        self.groups = groups
        self.isStatic = isStatic
        _filter = State(initialValue: filter)
        _folds = State(initialValue: folds)
    }

    private var list: InboxList { InboxList(items: items, signatures: signatures, filter: filter, groups: groups) }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Inbox.summary(requests: situation.mine + signatures.count, waiting: situation.waitingOnYou)).font(.subheadline).wrapping()
            kinds
            if list.isEmpty { nothing } else { ForEach(list.sections) { section($0) } }
        }
    }

    private var kinds: some View {
        InboxKindChips(filter: $filter, groups: groups)
    }

    private var nothing: some View {
        VStack(spacing: 10) {
            Image(systemName: "tray").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(list.isNarrowed ? Ja.Inbox.noMatchTitle : Ja.Inbox.emptyTitle).font(.headline).multilineTextAlignment(.center)
            Text(list.isNarrowed ? Ja.Inbox.noMatchText : Ja.Inbox.emptyText).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if list.isNarrowed {
                Button(Ja.Inbox.clearConditions) { filter = .all }.buttonStyle(.bordered)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 28)
    }

    @ViewBuilder
    private func section(_ section: InboxSection) -> some View {
        let isFolded = folds.isFolded(section.key)
        Button {
            folds.toggle(section.key)
        } label: {
            HStack(spacing: 8) {
                Image(systemName: isFolded ? "chevron.right" : "chevron.down").font(.caption).foregroundStyle(.secondary).frame(width: 12).accessibilityHidden(true)
                Text(section.heading).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                Text("\(section.count)").font(.subheadline.monospacedDigit()).foregroundStyle(.secondary)
                Spacer(minLength: 0)
            }
            .padding(.top, 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(isFolded ? Ja.Inbox.foldedGroup(section.heading, count: section.count) : Ja.Inbox.openGroup(section.heading, count: section.count))
        .accessibilityAddTraits(.isHeader)
        if !isFolded {
            ForEach(section.signatures) { SignatureCard(item: $0, now: now) }
            ForEach(section.items) { item in
                let card = InboxCard(item: item, now: now)
                if isStatic { card } else { NavigationLink(value: item.id) { card }.buttonStyle(.plain) }
            }
        }
    }
}
#endif
