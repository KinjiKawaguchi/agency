#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The タスク tab of a unit's page: the unit's tasks and projects, read from the owner's tickets of the org (`web/src/pages/org-chart/ui/tabs/tasks`). The read is the owner's alone and is the one the
/// tasks page makes (`TicketsStore`), so the tab is offered as that page is: the page's access says whether it is here at all (`TicketsStore.access(of:)`), and what the tab draws is only
/// what that read gave. While it is read, the words stay and only the values are bars; a read that failed says so here.
struct UnitTasksTab: View {
    let org: String
    let chart: OrgChartAnswer
    let tree: UnitTree
    let unit: String
    let tickets: TicketsStore
    let onSignInAgain: () -> Void
    /// Where the tab was entered from, when it was entered from the page of a member.
    var start: TaskStart?

    /// Whether the org's tasks were read: they scroll on their own (the board's columns do), and what stands in their place scrolls here.
    private var isAnswered: Bool { tickets.orgs.first(where: { $0.id == org })?.answer != nil }

    /// Whether the read has something to say above the tasks (`readLine`).
    private var hasReadLine: Bool {
        guard !tickets.needsSignIn else { return true }
        guard let read = tickets.orgs.first(where: { $0.id == org }) else { return false }
        return read.isStale && read.readNotice != nil
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if hasReadLine { readLine.padding(.horizontal, Theme.gutter).padding(.top, Theme.spacing) }
            if isAnswered { board } else { UnitTabScroll { board } }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .polling {
            await tickets.refresh()
            await tickets.progress?.refresh(org: org)
        }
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
    private var board: some View {
        if let read = tickets.orgs.first(where: { $0.id == org }) {
            switch (read.answer, read.failure) {
            case (let answer?, _): UnitTasksView(chart: chart, tree: tree, unit: unit, answer: answer, isWhole: !read.isStale, start: start, store: tickets)
            case (nil, let why?): FailedRegion(what: Ja.UnitTasks.what, why: why) { Task { await tickets.refresh() } }
            case (nil, nil): UnitTasksSkeleton()
            }
        } else if let why = tickets.failureReason {
            FailedRegion(what: Ja.UnitTasks.what, why: why) { Task { await tickets.refresh() } }
        } else {
            UnitTasksSkeleton()
        }
    }
}

private struct UnitPageStackedKey: EnvironmentKey { static let defaultValue = false }

extension EnvironmentValues {
    /// Whether the unit's page is a screen pushed on a navigation stack (the tree alone on a phone), and not a side beside the tree.
    var isUnitPageStacked: Bool {
        get { self[UnitPageStackedKey.self] }
        set { self[UnitPageStackedKey.self] = newValue }
    }
}

/// What the tab's content is set in when it scrolls with the page: the page's gutter at its sides and a space above and below.
struct UnitTabScroll<Content: View>: View {
    private let content: Content

    init(@ViewBuilder content: () -> Content) { self.content = content() }

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, Theme.gutter)
                .padding(.vertical, Theme.spacing)
                .frame(maxWidth: .infinity, alignment: .leading)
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

/// Where a unit's タスク tab is entered from outside it, from the page of a member: the task whose detail opens first (its way back is named for the member and leaves to their page), or the
/// narrowing the tab starts with.
struct TaskStart {
    var task: UnitTask?
    var filters: TaskFilters = .none
    /// What the way back is named for.
    var backName: String
    /// Leaves to where the tab was entered from.
    var onLeave: () -> Void
}

/// The tasks and the projects of a unit: the tickets of every team that runs in it or under it, merged, as a list by state or as the projects with how far each is. A team that did not
/// answer is named, never counted as having none. What is cut from the answer is worked out when the view is made, and not again for a switch or a narrowing; the parent makes the view again when its own body runs, so a new read, or anything else that runs the parent, works it out again.
struct UnitTasksView: View {
    enum Shown { case tasks, projects }
    /// How the tasks are drawn: by state down the page, or by state side by side.
    enum Layout { case list, board }

    private let chart: OrgChartAnswer
    private let scoped: UnitTasks
    private let items: (tasks: [UnitTask], projects: [UnitProject])
    @State private var shown: Shown
    @State private var filters: TaskFilters
    @State private var layout: Layout
    @State private var showDone: Bool
    /// Whether the answer is whole for every team that answered: false while the last read failed and the tasks are the earlier ones.
    private let isWhole: Bool
    /// Where the priority of a task is decided from its detail; `nil` where the app has none, and the detail only shows it.
    private let store: TicketsStore?
    /// The org the answer is of: the node reads and decides by it.
    private let org: String
    /// The unit whose page it is: a project's aim says "this unit" where the project's team is that unit.
    private let unit: String
    /// The task whose detail is open, as it was last read; the one that was opened last, kept after the way back (marked in the list and the board); and the row the way back gives the screen reader's focus.
    @State private var opened: UnitTask?
    @State private var selected: String?
    @State private var focusRequest: String?
    /// Where the open detail was entered from, until its way back has been taken.
    @State private var start: TaskStart?
    /// The project whose detail is open, as it was last read, and the one that was opened last, kept after the way back (marked in the list). A task opened from the project goes back to it.
    @State private var openedProject: UnitProject?
    @State private var selectedProject: String?

    /// - Parameters:
    ///   - shown: the list the switch starts at.
    ///   - filters: the narrowings the tab starts with.
    ///   - layout: how the tasks are drawn when they are the ones shown.
    ///   - showDone: whether the board has the column of the finished tasks.
    ///   - isWhole: whether the answer is whole: a task that a whole answer no longer has closes its detail.
    ///   - opened: the task whose detail is open to start with.
    init(
        chart: OrgChartAnswer, tree: UnitTree, unit: String, answer: OrgTicketsAnswer, shown: Shown = .tasks, filters: TaskFilters = .none,
        layout: Layout = .list, showDone: Bool = false, isWhole: Bool = true, opened: UnitTask? = nil, start: TaskStart? = nil, store: TicketsStore? = nil
    ) {
        self.chart = chart
        self.isWhole = isWhole
        self.store = store
        self.org = answer.org
        self.unit = unit
        let scoped = UnitTasksScope.tasks(of: answer, teams: UnitTasksScope.teams(of: unit, in: tree))
        self.scoped = scoped
        let made = UnitTaskItems.items(of: scoped.teams, copies: .merged)
        items = made
        _shown = State(initialValue: shown)
        _filters = State(initialValue: start?.filters ?? filters)
        _layout = State(initialValue: layout)
        _showDone = State(initialValue: showDone)
        _opened = State(initialValue: start?.task ?? opened)
        // An address names a task by the team it asks for, which may be any team that lists it: the row is the one the tab draws for it.
        _selected = State(initialValue: (start?.task ?? opened).map { UnitTaskItems.taskKey(in: made.tasks, key: $0.key) })
        // Only a task opened from a page has a way back to it; a narrowing alone starts the tab where it is.
        _start = State(initialValue: start?.task == nil ? nil : start)
    }

    /// Whether the unit's page is a screen pushed on a navigation stack: then a task and a project are screens pushed over it.
    @Environment(\.isUnitPageStacked) private var isStacked

    private var stack: UnitDetailStack { UnitDetailStack(isStacked: isStacked, project: openedProject?.key, task: opened?.key) }

    var body: some View {
        Group {
            switch stack.placement {
            case .inTab: inTab
            case .pushed: pushed
            }
        }
        .environment(\.taskOpening, taskOpening)
        .environment(\.projectOpening, projectOpening)
    }

    private var taskOpening: TaskOpening { TaskOpening(selected: selected, focusRequest: focusRequest, open: open) }
    private var projectOpening: ProjectOpening { ProjectOpening(selected: selectedProject, open: openProject) }

    /// The detail of the open task in the tab's place, or the project's, or the list.
    @ViewBuilder
    private var inTab: some View {
        switch opened.map(resolution) {
        case .shown(let task)?: taskDetail(task)
        case .closed?: projectScreen.onAppear(perform: close)
        case nil: projectScreen
        }
    }

    /// The list, with the open project and the open task each a screen pushed over it: the bar's back and the swipe are one step back, and popping a screen is its way back.
    private var pushed: some View {
        listing
            .navigationDestination(isPresented: Binding(get: { stack.pushesProject }, set: { if !$0 { closeProject() } })) {
                pushedProject
                    .navigationDestination(isPresented: Binding(get: { stack.pushesTaskOverProject }, set: { if !$0 { close() } })) { pushedTask }
            }
            .navigationDestination(isPresented: Binding(get: { stack.pushesTaskOverList }, set: { if !$0 { close() } })) { pushedTask }
    }

    /// The task's own screen; one gone from a whole answer pops it. A pushed screen is given what opens a task again, since it does not stand inside the tab's views.
    @ViewBuilder
    private var pushedTask: some View {
        Group {
            switch opened.map(resolution) {
            case .shown(let task)?: taskDetail(task).navigationTitle(task.ticket.ref)
            case .closed?, nil: Color.clear.onAppear(perform: close)
            }
        }
        .environment(\.taskOpening, taskOpening)
        .environment(\.projectOpening, projectOpening)
    }

    @ViewBuilder
    private var pushedProject: some View {
        Group {
            switch openedProject.map(projectResolution) {
            case .shown(let project)?: projectDetail(project).navigationTitle(project.epic.ticket.ref)
            case .closed?, nil: Color.clear.onAppear(perform: closeProject)
            }
        }
        .environment(\.taskOpening, taskOpening)
        .environment(\.projectOpening, projectOpening)
    }

    /// The task's way back of its own: only in the tab's place, since a pushed screen has the bar's back and the swipe.
    private var taskWayBack: (() -> Void)? {
        guard stack.hasWayBackInPage else { return nil }
        return { close() }
    }

    /// The project's way back of its own: only in the tab's place.
    private var projectWayBack: (() -> Void)? {
        guard stack.hasWayBackInPage else { return nil }
        return { closeProject() }
    }

    /// A task's detail; its way back of its own is drawn only in the tab's place.
    private func taskDetail(_ task: UnitTask) -> some View {
        UnitTabScroll {
            UnitTaskDetailView(task: task, teamName: JaFormat.list(task.teams.map(label(of:))), unanswered: scoped.unavailable.first { task.teams.contains($0.team) }.map { label(of: $0.team) }, priority: store.map { (org, $0) }, onBack: taskWayBack, backName: start?.backName ?? (openedProject == nil ? Ja.UnitTasks.Detail.back : Ja.UnitTasks.Detail.project))
                .onChange(of: task) { _, now in opened = now }
        }
    }

    /// The detail of the open project over the list, or the list.
    @ViewBuilder
    private var projectScreen: some View {
        switch openedProject.map(projectResolution) {
        case .shown(let project)?: projectDetail(project)
        case .closed?: listing.onAppear(perform: closeProject)
        case nil: listing
        }
    }

    /// A project's detail; its way back of its own is drawn only in the tab's place.
    private func projectDetail(_ project: UnitProject) -> some View {
        UnitTabScroll {
            ProjectDetailView(
                project: project, tasks: items.tasks, teamName: JaFormat.list(project.teams.map(label(of:))), teamNameOf: scoped.teams.count > 1 ? { label(of: $0) } : nil,
                unanswered: scoped.unavailable.first { project.teams.contains($0.team) }.map { label(of: $0.team) }, priority: store.map { (org, $0) },
                aim: store?.aims.map { AimSource(org: org, chart: chart, store: $0, isTeamsPage: unit == project.team) }, onBack: projectWayBack
            )
            .onChange(of: project) { _, now in openedProject = now }
        }
    }

    /// Whether the project that is open is still there: one that the whole answer for its team no longer has is gone, and one whose team did not answer stays as it was last read.
    private func projectResolution(of project: UnitProject) -> UnitProjectDetail.Resolution {
        let answered = project.teams.contains { team in !scoped.unavailable.contains { $0.team == team } }
        return UnitProjectDetail.resolve(key: project.key, in: items.projects, lastRead: project, isWhole: isWhole && answered)
    }

    private func openProject(key: String) {
        guard let project = items.projects.first(where: { $0.key == key }) else { return }
        selectedProject = project.key
        openedProject = project
    }

    /// The way back from a project: to the list, with the project marked. A task opened from it closes with it, so that it is not pushed again over the list.
    private func closeProject() {
        if opened != nil { opened = nil }
        openedProject = nil
    }

    /// Whether the detail that is open is still there: a task that the whole answer for its team no longer has is gone, and one whose team did not answer stays as it was last read.
    private func resolution(of task: UnitTask) -> UnitTaskDetail.Resolution {
        let answered = task.teams.contains { team in !scoped.unavailable.contains { $0.team == team } }
        return UnitTaskDetail.resolve(key: task.key, in: items.tasks, lastRead: task, isWhole: isWhole && answered)
    }

    private func open(_ task: UnitTask) {
        focusRequest = nil
        selected = task.key
        opened = task
    }

    /// The way back: to the list or the board it was opened from, with the screen reader on the row it came from.
    private func close() {
        focusRequest = selected
        opened = nil
        // A detail entered from a member's page goes back to it, once.
        if let from = start {
            start = nil
            from.onLeave()
        }
    }

    @ViewBuilder
    private var listing: some View {
        // The team a task comes from is named only where tasks come from more than one team: in a unit of one team it would say the same on every row.
        let teamName: ((String) -> String)? = scoped.teams.count > 1 ? { label(of: $0) } : nil
        if scoped.hasTeam && !(items.tasks.isEmpty && items.projects.isEmpty) {
            let assignees = UnitTaskList.assignees(of: shown == .tasks ? items.tasks.map(\.ticket) : UnitTaskList.projectTickets(items.projects))
            let projectChoices = items.projects.map { ($0.key, $0.epic.ticket.title) }
            let offered = filters.offered(assignees: assignees, projects: projectChoices.map(\.0), showsNoProject: shown == .tasks)
            let tasks = UnitTaskList.tasks(items.tasks, matching: offered)
            // The board has the page's height to itself, its columns scroll; a narrowing that matches nothing says so in the list's place.
            if shown == .tasks && layout == .board && !(tasks.isEmpty && offered.isNarrowing) {
                VStack(alignment: .leading, spacing: Theme.spacing) {
                    controls(assignees: assignees, projects: projectChoices, offered: offered).padding(.horizontal, Theme.gutter)
                    UnitTaskBoard(tasks: tasks, showDone: showDone, teamName: teamName)
                }
                .padding(.top, Theme.spacing)
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                UnitTabScroll {
                    VStack(alignment: .leading, spacing: Theme.spacing) {
                        controls(assignees: assignees, projects: projectChoices, offered: offered)
                        list(matching: offered, teamName: teamName)
                    }
                }
            }
        } else {
            UnitTabScroll {
                VStack(alignment: .leading, spacing: Theme.spacing) {
                    if !scoped.unavailable.isEmpty { missing(scoped.unavailable) }
                    if !scoped.hasTeam {
                        notice(Ja.UnitTasks.NoTeam.title, Ja.UnitTasks.NoTeam.text)
                    } else if items.tasks.isEmpty && items.projects.isEmpty {
                        if scoped.unavailable.isEmpty { notice(Ja.UnitTasks.Empty.title, Ja.UnitTasks.Empty.text) }
                    }
                }
            }
        }
    }

    /// What stands above the tasks: the teams that did not answer, the switch between tasks and projects, the narrowings, and for the tasks how they are laid out.
    private func controls(assignees: [String], projects: [(String, String)], offered: TaskFilters) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !scoped.unavailable.isEmpty { missing(scoped.unavailable) }
            let counts = UnitTaskList.counts(tasks: items.tasks, projects: items.projects)
            switcher(tasks: counts.tasks, projects: counts.projects)
            TaskFilterBar(
                filters: Binding(get: { offered }, set: { filters = $0 }), assignees: assignees, projects: projects, showsNoProject: shown == .tasks
            )
            if shown == .tasks { layoutBar }
        }
    }

    /// The list by state or the board, and on the board whether the finished tasks have a column.
    private var layoutBar: some View {
        FlowLine(spacing: 8) {
            Button(Ja.UnitTasks.Layout.list) { layout = .list }.buttonStyle(ChoiceStyle(isSelected: layout == .list))
            Button(Ja.UnitTasks.Layout.board) { layout = .board }.buttonStyle(ChoiceStyle(isSelected: layout == .board))
            if layout == .board { Toggle(Ja.UnitTasks.showDone, isOn: $showDone).font(.subheadline).fixedSize() }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.Layout.label)
    }

    private func label(of team: String) -> String { chart.units.first { $0.id == team }?.label ?? team }

    @ViewBuilder
    private func list(matching filters: TaskFilters, teamName: ((String) -> String)?) -> some View {
        let tasks = UnitTaskList.tasks(items.tasks, matching: filters)
        let projects = UnitTaskList.projects(items.projects, matching: filters)
        if (shown == .tasks ? tasks.isEmpty : projects.isEmpty) && filters.isNarrowing {
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.UnitTasks.NoMatch.text).font(.subheadline).foregroundStyle(.secondary).wrapping()
                Button(Ja.UnitTasks.NoMatch.remove) { self.filters = .none }
                    .font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget).contentShape(Rectangle())
            }
        } else if shown == .tasks {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(UnitTaskList.groups(of: tasks)) { TaskGroupView(group: $0, teamName: teamName) }
            }
        } else {
            ProjectProgressSection(projects: projects, teamName: teamName, progress: store?.progress, org: org, teams: scoped.teams.map(\.team))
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
                Text("・" + (one.reason == nil ? Ja.UnitTasks.notNamed(label(of: one.team)) : Ja.UnitTasks.missing(label(of: one.team)))).font(.subheadline).wrapping()
            }
        }
        .foregroundStyle(Theme.warning)
        .notice(Theme.warning)
    }

    private func switcher(tasks: Int, projects: Int) -> some View {
        UnderlineTabs(
            items: [Shown.tasks, .projects],
            title: { $0 == .tasks ? Ja.UnitTasks.tasks(JaFormat.integer(tasks)) : Ja.UnitTasks.projects(JaFormat.integer(projects)) },
            label: Ja.UnitTasks.switchLabel, selection: $shown
        )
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
            if filters.isNarrowing {
                Button(Ja.UnitTasks.Filters.remove) { filters = .none }
                    .font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget).contentShape(Rectangle())
            }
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
            if let current = choices.first(where: { $0.0 == selection.wrappedValue }) {
                HStack(spacing: 4) {
                    Text("\(title) \(current.1)").lineLimit(1)
                    Image(systemName: "chevron.down").font(.caption2.weight(.semibold)).accessibilityHidden(true)
                }
                .font(.subheadline).frame(minHeight: Theme.minTarget).contentShape(Rectangle())
            }
        }
        .menuIndicator(.hidden)
        .accessibilityLabel(title)
    }
}
#endif
