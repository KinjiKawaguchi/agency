#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The screen of all the work without a navigation stack around it, so that the organization screen can hold it as a page. Every word is
/// worked out by `TicketsScreenContent`; this view only places them.
struct TicketsPage: View {
    let store: TicketsStore
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                banner
                if let failure = store.priorityFailure {
                    Text(failure).font(.subheadline).foregroundStyle(Theme.danger).wrapping().card()
                }
                if store.hasAnswered {
                    Text(Ja.Tickets.lead).font(.subheadline).foregroundStyle(.secondary).wrapping()
                    ForEach(store.orgs) { org in
                        OrgTicketsView(content: store.content(of: org), label: store.orgs.count > 1 ? org.label : nil, store: store)
                    }
                }
            }
            .padding(Theme.gutter)
        }
        .refreshable { await store.refresh() }
        .polling { await store.refresh() }
    }

    @ViewBuilder
    private var banner: some View {
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .card()
        } else if case .failed(let reason) = store.loading {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.loadFailed(reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                Button(Ja.Desk.reload) { Task { await store.refresh() } }.buttonStyle(.bordered)
            }
            .card()
        } else if !store.hasAnswered {
            SkeletonCard()
        }
    }
}

/// One org's tickets: the teams that are not here, the epics by priority, the finished epics folded, and the tickets in no epic.
private struct OrgTicketsView: View {
    let content: TicketsScreenContent
    /// The org's name, said only when the owner has several.
    let label: String?
    let store: TicketsStore
    @State private var isFinishedOpen = false
    /// The groups folded to their count that the owner has opened.
    @State private var openEpicGroups: Set<TicketGroup> = []
    @State private var openLooseGroups: Set<TicketGroup> = []
    @State private var openDoneGroups: Set<TicketGroup> = []

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if let label { Text(label).font(.title3.bold()).wrapping() }
            if let notice = content.notice {
                Text(notice).font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            if !content.missing.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.Tickets.teamsMissing).font(.subheadline).wrapping()
                    ForEach(content.missing, id: \.self) { Text($0).font(.footnote).wrapping() }
                }
                .padding(.leading, 8)
                .overlay(alignment: .leading) { Rectangle().fill(Theme.warning).frame(width: 3) }
            }
            if content.isEmpty {
                Text(Ja.Tickets.empty).foregroundStyle(.secondary).wrapping()
            }
            if !content.epicSections.isEmpty || content.finishedTitle != nil {
                Text(Ja.Tickets.epics).font(.headline)
                ForEach(content.epicSections) { section in
                    Text(section.title).font(.subheadline.bold())
                    if section.isFolded {
                        DisclosureGroup(section.foldedTitle, isExpanded: isOpen(section.group, in: $openEpicGroups)) {
                            LazyVStack(alignment: .leading, spacing: Theme.spacing) {
                                ForEach(section.lines) { EpicView(epic: $0, store: store) }
                            }
                        }
                        .font(.subheadline.bold())
                    } else {
                        ForEach(section.lines) { EpicView(epic: $0, store: store) }
                    }
                }
                if let title = content.finishedTitle {
                    DisclosureGroup(title, isExpanded: $isFinishedOpen) {
                        ForEach(content.finished) { EpicView(epic: $0, store: store) }
                    }
                }
            }
            if !content.looseSections.isEmpty {
                Text(Ja.Tickets.withoutEpic).font(.headline)
                ForEach(content.looseSections) { section in
                    Text(section.title).font(.subheadline.bold())
                    if section.isFolded {
                        DisclosureGroup(section.foldedTitle, isExpanded: isOpen(section.group, in: $openLooseGroups)) { looseLines(section.openLines) }
                            .font(.subheadline.bold())
                    } else if !section.openLines.isEmpty {
                        looseLines(section.openLines)
                    }
                    if !section.doneLines.isEmpty {
                        DisclosureGroup(section.doneTitle, isExpanded: isOpen(section.group, in: $openDoneGroups)) { looseLines(section.doneLines) }
                            .font(.subheadline.bold())
                    }
                }
            }
        }
    }
}

extension OrgTicketsView {
    /// Tickets in no epic, in a card; drawn lazily, so that a long run builds only the rows that are on screen.
    fileprivate func looseLines(_ lines: [TicketLine]) -> some View {
        LazyVStack(alignment: .leading, spacing: 8) {
            ForEach(lines) { TicketView(ticket: $0, store: store) }
        }
        .card()
    }

    /// Whether a folded group is open, as a binding on the set of the groups the owner has opened.
    fileprivate func isOpen(_ group: TicketGroup, in set: Binding<Set<TicketGroup>>) -> Binding<Bool> {
        Binding(
            get: { set.wrappedValue.contains(group) },
            set: { isOn in
                if isOn { set.wrappedValue.insert(group) } else { set.wrappedValue.remove(group) }
            }
        )
    }
}

private struct EpicView: View {
    let epic: EpicLine
    let store: TicketsStore

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            TicketHeader(ticket: epic.ticket, isEpic: true, store: store)
            Text(([epic.progress] + epic.ticket.facts).joined(separator: "  ")).font(.footnote).foregroundStyle(.secondary).wrapping()
            if epic.children.isEmpty {
                Text(Ja.Tickets.noChildren).font(.footnote).foregroundStyle(.secondary)
            } else {
                ForEach(epic.children) { child in
                    Divider()
                    TicketView(ticket: child, store: store)
                }
            }
        }
        .card()
    }
}

private struct TicketView: View {
    let ticket: TicketLine
    let store: TicketsStore

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            TicketHeader(ticket: ticket, isEpic: false, store: store)
            Text(ticket.facts.joined(separator: "  ")).font(.footnote).foregroundStyle(.secondary).wrapping()
            if !ticket.pullRequests.isEmpty {
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(ticket.pullRequests, id: \.self) { Text($0).font(.footnote).wrapping() }
                }
                .accessibilityElement(children: .combine)
                .accessibilityLabel(Ja.Tickets.pullRequests)
            }
        }
    }
}

private struct TicketHeader: View {
    let ticket: TicketLine
    let isEpic: Bool
    let store: TicketsStore

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(ticket.title).font(isEpic ? .headline : .subheadline.bold()).wrapping()
            HStack(spacing: 8) {
                Text(ticket.ref).font(.caption.monospaced()).foregroundStyle(.secondary)
                Text(ticket.priority).font(.caption.bold())
                if !ticket.isHandedOut {
                    Text(Ja.Tickets.notHandedOut).font(.caption).foregroundStyle(.secondary)
                }
            }
            if store.canPrioritize, ticket.prioritizeWith != nil { PriorityMenu(ticket: ticket, store: store) }
        }
    }
}

/// Where the owner sets a ticket's priority: only for a ticket that has a target to set it by, and only on a node that takes priorities. The
/// pick is signed by this device and kept like any decision (the sending tray); the ticket shows the new value when the node's answer says it.
private struct PriorityMenu: View {
    let ticket: TicketLine
    let store: TicketsStore

    var body: some View {
        Menu {
            ForEach(PriorityChoice.allCases) { choice in
                Button(Ja.Tickets.menuEntry(choice)) { Task { await store.setPriority(choice, of: ticket) } }
            }
        } label: {
            Label(Ja.Tickets.setPriority, systemImage: "flag").font(.caption)
        }
        .disabled(store.settingPriority.contains(ticket.id))
        .accessibilityLabel(Ja.Tickets.pickFor(ticket.title))
    }
}
#endif
