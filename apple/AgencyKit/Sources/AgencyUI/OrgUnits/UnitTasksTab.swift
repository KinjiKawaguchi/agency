#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The タスク tab of a unit's page: the unit's tasks and projects, read from the owner's tickets of the org (`web/src/units/tabs/tasks`). The read is the owner's alone and is the one the
/// tasks page makes (`TicketsStore`), so the tab is offered as that page is: the page's access says whether it is here at all (`TicketsStore.access(of:)`), and what the tab draws is only
/// what that read gave. While it is read, the words stay and only the values are bars; a read that failed says so here.
struct UnitTasksTab: View {
    let org: String
    let chart: OrgChartAnswer
    let tree: UnitTree
    let unit: String
    let tickets: TicketsStore
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, Theme.gutter)
                .padding(.vertical, Theme.spacing)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling { await tickets.refresh() }
    }

    /// What the last read says first: that the sign-in ended in it, or, for an org read before and not again, that the tasks below are the earlier ones and when they were read.
    @ViewBuilder
    private var readLine: some View {
        if tickets.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .notice(Theme.warning)
        } else if let read = tickets.orgs.first(where: { $0.id == org }), read.isStale, let line = read.readNotice {
            Text(line).font(.subheadline).foregroundStyle(Theme.warning).wrapping().notice(Theme.warning)
        }
    }

    @ViewBuilder
    private var content: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            readLine
            board
        }
    }

    @ViewBuilder
    private var board: some View {
        if let read = tickets.orgs.first(where: { $0.id == org }) {
            switch (read.answer, read.failure) {
            case (let answer?, _): UnitTasksView(chart: chart, tree: tree, unit: unit, answer: answer)
            case (nil, let why?): FailedRegion(what: Ja.UnitTasks.what, why: why) { Task { await tickets.refresh() } }
            case (nil, nil): UnitTasksSkeleton()
            }
        } else if case .failed(let why) = tickets.loading {
            FailedRegion(what: Ja.UnitTasks.what, why: why) { Task { await tickets.refresh() } }
        } else {
            UnitTasksSkeleton()
        }
    }
}

/// The shape of the tab while its answer is read: the words the tab always has stay, and only the values that come from the node are bars (the counts on the switch, and the rows).
struct UnitTasksSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            HStack(spacing: 8) {
                switchLabel(Ja.UnitTasks.tasks(""))
                switchLabel(Ja.UnitTasks.projects(""))
            }
            ForEach(0..<5, id: \.self) { _ in
                Theme.hairline.frame(height: 1)
                SkeletonLines(lines: 1).padding(.vertical, 6)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.UnitTasks.loading)
    }

    private func switchLabel(_ words: String) -> some View {
        HStack(spacing: 4) {
            Text(words).font(.subheadline)
            Text("00").font(.subheadline).redacted(reason: .placeholder)
        }
        .padding(.horizontal, 10)
        .frame(minHeight: 32)
        .overlay(Theme.controlCorner.stroke(Theme.hairline, lineWidth: 1))
    }
}

/// The tasks and the projects of a unit: the tickets of every team that runs in it or under it, merged, as a list by state or as the projects with how far each is. A team that did not
/// answer is named, never counted as having none. What is cut from the answer is worked out when the view is made, and not again for a switch or a narrowing; the parent makes the view again when its own body runs, so a new read, or anything else that runs the parent, works it out again.
struct UnitTasksView: View {
    enum Shown { case tasks, projects }

    private let chart: OrgChartAnswer
    private let scoped: UnitTasks
    private let items: (tasks: [UnitTask], projects: [UnitProject])
    @State private var shown: Shown
    @State private var filters: TaskFilters

    /// - Parameters:
    ///   - shown: the list the switch starts at.
    ///   - filters: the narrowings the tab starts with.
    init(chart: OrgChartAnswer, tree: UnitTree, unit: String, answer: OrgTicketsAnswer, shown: Shown = .tasks, filters: TaskFilters = .none) {
        self.chart = chart
        let scoped = UnitTasksScope.tasks(of: answer, teams: UnitTasksScope.teams(of: unit, in: tree))
        self.scoped = scoped
        items = UnitTaskItems.items(of: scoped.teams)
        _shown = State(initialValue: shown)
        _filters = State(initialValue: filters)
    }

    var body: some View {
        // The team a task comes from is named only where tasks come from more than one team: in a unit of one team it would say the same on every row.
        let teamName: ((String) -> String)? = scoped.teams.count > 1 ? { label(of: $0) } : nil
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !scoped.unavailable.isEmpty { missing(scoped.unavailable) }
            if !scoped.hasTeam {
                notice(Ja.UnitTasks.NoTeam.title, Ja.UnitTasks.NoTeam.text)
            } else if items.tasks.isEmpty && items.projects.isEmpty {
                if scoped.unavailable.isEmpty { notice(Ja.UnitTasks.Empty.title, Ja.UnitTasks.Empty.text) }
            } else {
                switcher(tasks: UnitTaskItems.openCount(items.tasks), projects: items.projects.count)
                let assignees = UnitTaskList.assignees(of: shown == .tasks ? items.tasks.map(\.ticket) : items.projects.map(\.epic.ticket))
                let projectChoices = items.projects.map { ($0.key, $0.epic.ticket.title) }
                let offered = filters.offered(assignees: assignees, projects: projectChoices.map(\.0), showsNoProject: shown == .tasks)
                TaskFilterBar(
                    filters: Binding(get: { offered }, set: { filters = $0 }), assignees: assignees, projects: projectChoices, showsNoProject: shown == .tasks
                )
                list(matching: offered, teamName: teamName)
            }
        }
    }

    private func label(of team: String) -> String { chart.units.first { $0.id == team }?.label ?? team }

    @ViewBuilder
    private func list(matching filters: TaskFilters, teamName: ((String) -> String)?) -> some View {
        let tasks = UnitTaskList.tasks(items.tasks, matching: filters)
        let projects = UnitTaskList.projects(items.projects, matching: filters)
        if (shown == .tasks ? tasks.isEmpty : projects.isEmpty) && filters.isNarrowing {
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.UnitTasks.NoMatch.text).font(.subheadline).foregroundStyle(.secondary).wrapping()
                Button(Ja.UnitTasks.NoMatch.remove) { self.filters = .none }.font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor)
            }
        } else if shown == .tasks {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(UnitTaskList.groups(of: tasks)) { TaskGroupView(group: $0, teamName: teamName) }
            }
        } else {
            ProjectListView(projects: projects, teamName: teamName)
        }
    }

    private func notice(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.headline)
            Text(text).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    private func missing(_ teams: [MissingTeam]) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(Ja.UnitTasks.teamsMissing).font(.subheadline).wrapping()
            ForEach(teams, id: \.team) { one in
                Text("・" + Ja.UnitTasks.missing(label(of: one.team), one.reason ?? Ja.UnitTasks.notNamed)).font(.subheadline).wrapping()
            }
        }
        .foregroundStyle(Theme.warning)
        .notice(Theme.warning)
    }

    private func switcher(tasks: Int, projects: Int) -> some View {
        HStack(spacing: 8) {
            Button(Ja.UnitTasks.tasks(JaFormat.integer(tasks))) { shown = .tasks }.buttonStyle(ChoiceStyle(isSelected: shown == .tasks))
            Button(Ja.UnitTasks.projects(JaFormat.integer(projects))) { shown = .projects }.buttonStyle(ChoiceStyle(isSelected: shown == .projects))
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.switchLabel)
    }
}

/// The three narrowings of the tab, each a labelled choice that starts at 「すべて」, and the button that takes them off.
struct TaskFilterBar: View {
    @Binding var filters: TaskFilters
    let assignees: [String]
    /// The key and the title of each project of the unit.
    let projects: [(key: String, title: String)]
    /// Only the tasks' list narrows to a task in no project; the projects' list names the project itself.
    let showsNoProject: Bool

    var body: some View {
        FlowLine(spacing: 12) {
            menu(Ja.UnitTasks.Filters.priority, selection: $filters.priority, choices: UnitTaskList.priorityChoices.map { ($0, priorityWord($0)) })
            menu(Ja.UnitTasks.Filters.assignee, selection: $filters.assignee, choices: [(.all, Ja.UnitTasks.Filters.all), (.none, Ja.UnitTasks.Filters.unassigned)] + assignees.map { (.only($0), $0) })
            menu(
                Ja.UnitTasks.Filters.project, selection: $filters.project,
                choices: [(.all, Ja.UnitTasks.Filters.all)] + (showsNoProject ? [(.none, Ja.UnitTasks.Filters.noProject)] : []) + projects.map { (.only($0.key), $0.title) }
            )
            if filters.isNarrowing { Button(Ja.UnitTasks.Filters.remove) { filters = .none }.font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.Filters.label)
    }

    private func priorityWord(_ choice: Narrowing<TicketPriority>) -> String {
        switch choice {
        case .all: Ja.UnitTasks.Filters.all
        case .none: Ja.UnitTasks.priority(nil)
        case .only(let priority): Ja.UnitTasks.priority(priority)
        }
    }

    private func menu<Value: Hashable & Sendable>(_ title: String, selection: Binding<Narrowing<Value>>, choices: [(Narrowing<Value>, String)]) -> some View {
        Menu {
            Picker(title, selection: selection) {
                ForEach(choices, id: \.0) { Text($0.1).tag($0.0) }
            }
        } label: {
            if let current = choices.first(where: { $0.0 == selection.wrappedValue }) { Text("\(title) \(current.1) ▾").font(.subheadline).lineLimit(1) }
        }
        .menuIndicator(.hidden)
        .accessibilityLabel(title)
    }
}
#endif
