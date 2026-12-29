#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The action of a unit page's head that asks for a task (a plus in a circle), on every tab of the page (`web/src/pages/org-chart/ui/tabs/tasks/NewTaskHeadAction.tsx`): it is drawn once the owner's
/// tickets of the org are read and only where the node lists the capability `createTicket`, this device can sign, and a team of the unit gave a place for a ticket. Nothing stands in its
/// place before that.
struct NewTaskHeadAction: View {
    let tickets: TicketsStore
    let org: String
    let unit: String
    let tree: UnitTree
    @State private var isAsking = false
    @State private var isSending = false
    @State private var failure: String?

    private var teams: [NewTask.Team] {
        guard tickets.canCreate, let answer = tickets.orgs.first(where: { $0.id == org })?.answer else { return [] }
        return NewTask.teams(ofUnit: unit, in: tree, answer: answer)
    }

    var body: some View {
        let teams = teams
        if !teams.isEmpty {
            Button { isAsking = true } label: {
                Image(systemName: "plus.circle").font(.title2).frame(minWidth: 44, minHeight: 44)
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
            .accessibilityLabel(Ja.NewTask.open)
            .sheet(isPresented: $isAsking, onDismiss: { failure = nil }) {
                NewTaskSheet(
                    teams: teams, teamName: { tree.units[$0]?.label ?? $0 }, failure: failure, isSending: isSending,
                    onCreate: { title, priority, place, team in send(title, priority, place, team) }, onCancel: { isAsking = false }
                )
            }
        }
    }

    /// Asks the store and then closes the sheet, or tells why it did not: a cancelled confirmation says nothing and keeps the sheet as it was.
    private func send(_ title: String, _ priority: TicketPriority?, _ place: NewTask.Place, _ team: String) {
        guard !isSending else { return }
        isSending = true
        failure = nil
        Task {
            let outcome = await tickets.createTicket(title: title, priority: priority, at: place, org: org, team: team)
            isSending = false
            switch outcome {
            case .kept: isAsking = false
            case .cancelled: break
            case .failed(let words): failure = words
            }
        }
    }
}

/// Asks for a new task: its title (required, at most 200 characters, counted as the node counts them), the project it goes under (the projects of the team that gave a place, and
/// 「プロジェクトなし」 where the team gave one), a priority if the owner wants one, and the team when the unit has more than one (`web/src/pages/org-chart/ui/tabs/tasks/NewTaskSheet.tsx`).
/// The request is signed (Face ID) and kept on the device, and the sheet closes at once: what could not be sent is told where decisions are. What was asked and why it failed come from
/// the head action, which owns the sending; the sheet owns only what the owner has typed and picked.
struct NewTaskSheet: View {
    let teams: [NewTask.Team]
    let teamName: (String) -> String
    let failure: String?
    let isSending: Bool
    let onCreate: (String, TicketPriority?, NewTask.Place, String) -> Void
    let onCancel: () -> Void

    @State private var teamIndex = 0
    @State private var placeIndex = 0
    @State private var typed: String
    @State private var priority: TicketPriority?
    @FocusState private var isFocused: Bool

    /// `title` is what is typed when the sheet opens.
    init(
        teams: [NewTask.Team], teamName: @escaping (String) -> String, title: String = "", failure: String?, isSending: Bool,
        onCreate: @escaping (String, TicketPriority?, NewTask.Place, String) -> Void, onCancel: @escaping () -> Void
    ) {
        self.teams = teams
        self.teamName = teamName
        self.failure = failure
        self.isSending = isSending
        self.onCreate = onCreate
        self.onCancel = onCancel
        _typed = State(initialValue: title)
    }

    private var team: NewTask.Team { teams[min(teamIndex, teams.count - 1)] }
    private var place: NewTask.Place { team.places[min(placeIndex, team.places.count - 1)] }
    private var problem: NewTask.TitleProblem? { NewTask.problem(of: typed) }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.NewTask.open).font(.title3.weight(.semibold)).wrapping()
            if teams.count > 1 { teamPicker }
            titleField
            if team.places.count > 1 || place.project != nil { projectPicker }
            priorityPicker
            if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
            buttons
        }
        .padding(Theme.gutter)
        .presentationDetents([.medium, .large])
        .roundSheet()
        .onAppear { isFocused = true }
    }

    private var teamPicker: some View {
        Picker(Ja.NewTask.team, selection: $teamIndex) {
            ForEach(Array(teams.enumerated()), id: \.offset) { index, one in Text(teamName(one.team)).tag(index) }
        }
        .onChange(of: teamIndex) { placeIndex = 0 }
    }

    private var titleField: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.NewTask.title).font(.subheadline).foregroundStyle(.secondary)
            TextField("", text: $typed)
                .focused($isFocused)
                .roundField(focused: $isFocused)
                .disabled(isSending)
                .accessibilityLabel(Ja.NewTask.title)
            Text(Ja.NewTask.count(JaFormat.integer(NewTask.length(of: typed)), JaFormat.integer(NewTask.titleMost)))
                .font(.caption).monospacedDigit().foregroundStyle(problem == .long ? Theme.danger : .secondary)
            if problem == .long { Text(Ja.NewTask.tooLong(JaFormat.integer(NewTask.titleMost))).font(.subheadline).foregroundStyle(Theme.danger).wrapping() }
            if problem == .hidden { Text(Ja.NewTask.hidden).font(.subheadline).foregroundStyle(Theme.danger).wrapping() }
        }
    }

    private var projectPicker: some View {
        Picker(Ja.NewTask.project, selection: $placeIndex) {
            ForEach(Array(team.places.enumerated()), id: \.offset) { index, one in Text(one.project ?? Ja.NewTask.noProject).tag(index) }
        }
    }

    private var priorityPicker: some View {
        Picker(Ja.NewTask.priority, selection: $priority) {
            Text(Ja.NewTask.noPriority).tag(TicketPriority?.none)
            ForEach(NewTask.priorities, id: \.self) { one in Text(Ja.UnitTasks.priority(one)).tag(TicketPriority?.some(one)) }
        }
    }

    private var buttons: some View {
        VStack(spacing: 8) {
            Button { onCreate(typed, priority, place, team.team) } label: { Text(Ja.NewTask.create).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(problem != nil || isSending)
            Button(action: onCancel) { Text(Ja.NewTask.cancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .controlSize(.large)
        }
    }
}
#endif
