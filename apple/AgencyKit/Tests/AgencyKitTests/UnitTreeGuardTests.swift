import Foundation
import Testing

/// The unit tree screen draws the model's rows and nothing the node has not given (agency#1577): a state dot only for a state the teams' views gave, never idle in place of one,
/// a placeholder while they are read, the model's slide, stack and level words, and the page of a unit with no tab until a tab slice makes it available. The views are SwiftUI,
/// which no test here compiles, so the source is read, as `UnitPageGuardTests` does.
@Suite("The unit tree screen draws the model's rows")
struct UnitTreeGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/OrgUnits/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("UnitsPage.swift", "let rows = UnitLayout.rows(", "the rows are the model's: the slide, the stack and the 20 at a time are tested there"),
        ("UnitsPage.swift", "of: tree, folded: folded[org, default: []], limits: limits[org, default: [:]],", "the rows are of what the viewer folded and asked to see more of, kept by org"),
        ("UnitsPage.swift", "members: { grouped[$0, default: []] }, seats: { seats[$0, default: []] }", "the seats no one has taken are rows of the tree"),
        ("UnitsPage.swift", "if let seats = UnitSeats.count(in: chart) { SeatCount(count: seats) }", "the count of seats is drawn only where the node says of some"),
        ("UnitTreeView.swift", "case .seat(let seat, let depth): UnitSeatRow(seat: seat, depth: depth)", "a seat's row is drawn, and is handed nothing to open"),
        ("UnitSeatViews.swift", "SeatCircle(diameter: 20) Text(seat.label)", "a seat's row is the dashed circle and the name"),
        ("UnitSeatViews.swift", ".frame(minHeight: Theme.minTarget) .tooltip(Ja.OrgUnits.notJoined)", "the long press of a seat's row has a target of 44 points"),
        ("UnitSeatViews.swift", ".tooltip(Ja.OrgUnits.notJoined) .accessibilityElement(children: .ignore) .accessibilityLabel(Ja.OrgUnits.seatLabel(seat.label))", "what the circle means is the row's tooltip and what the screen reader says"),
        ("UnitSeatViews.swift", ".tooltip(Ja.OrgUnits.notJoined) .accessibilityElement(children: .ignore) .accessibilityLabel(Ja.OrgUnits.seatsCount(count))", "the count of seats says what it counts in the same two ways"),
        ("UnitsPage.swift", "if !now.insert(unit).inserted { now.remove(unit) }", "a unit that is folded is opened by the same tap"),
        ("UnitsPage.swift", "now[unit, default: UnitLayout.page] += UnitLayout.page", "each ask for more adds one page of children"),
        ("UnitsPage.swift", "let states = store.memberStates(of: org)", "what the teams' views say is read once for the tree and the state tab alike"),
        ("UnitsPage.swift", "let grouped = UnitMembers.all(in: chart, states: states,", "the members of every place are grouped once for the chart, not found again for each row"),
        ("UnitsPage.swift", "selected: UnitsStack.marked(chosen: chosen?.id, lastLeft: lastLeft, isSplit: isSplit), reveal: lastLeft, isReadingStates", "the tree marks the unit that is in the chart, not a stale choice, and keeps the one just left"),
        ("UnitsPage.swift", "private func closeUnit(_ isOpen: Bool) { if !isOpen { lastLeft = selected ?? lastLeft; selected = nil; heldStart = nil } }", "popping a unit's page keeps the unit just left for the tree, forgets the task it was opened for, and leaves the member's page open under it"),
        ("UnitTreeView.swift", ".onChange(of: reveal) { _, unit in if let unit { proxy.scrollTo(\"unit:\\(unit)\") } }", "the unit is scrolled into view by the id its row has"),
        ("UnitsPage.swift", "UnitsStack(isSplit: isSplit, hasMember: opened != nil, hasUnit: selected != nil, isLeftForTasks: heldStart != nil)", "a page is pushed only for a unit that is in the chart (the one chosen), and the model says what is drawn"),
        ("UnitsPage.swift", "if one.id != id { selected = nil }", "the same unit id in another org is another unit: nothing stays chosen across orgs"),
        ("UnitsPage.swift", "store.askForChartIfNeeded(of: one.id)", "an org chosen on this page is read, so that its tree can be drawn"),
        ("UnitsPage.swift", "case .unavailable: OldNodeView()", "an org the node does not give a chart of in units says that the home node is old, in the web's words, and draws nothing in its place"),
        ("UnitsPage.swift", ".onChange(of: chosen == nil) { _, isGone in if isGone { selected = nil } }", "a unit that left the chart is no longer chosen"),
        ("UnitsPage.swift", "isReadingStates: store.isReadingStates(of: org)", "a dot not there yet is a placeholder while the teams are read"),
        ("UnitsPage.swift", "case .state: .available case .tasks: tickets.access(of: org) case .results: outcomes?.resultsAccess(of: org) ?? .none case .budget: unit.flatMap { unit in budgets?.access(org: org, unit: unit) } ?? .none case .goal: .available", "the page of a unit offers a tab only when its slice makes it available (agency#1578): the state tab always, the tasks tab as the owner's read of the org's tickets says, the results tab as the owner's read of the org's numbers says, the budget tab as the node's answer of the org's unit budgets or of the budgets of the teams under the unit says, and the goal tab always, since the targets are in the chart"),
        ("UnitsPage.swift", "UnitBudgetTab( budgets: budgets.budgets, spend: budgets.spend, funding: budgets.funding, change: budgets.change, org: org, unit: unit.id, tree: tree,", "the budget tab draws the unit's own row of the node's answer and the spend of the teams under it"),
        ("UnitsPage.swift", "onOpenUnit: { opened = nil; selected = $0; self.tab = .budget }", "a unit in the breakdown opens its own budget tab, and closes a member page that stood beside the tree"),
        ("UnitsPage.swift", "await budgets?.spend.refresh(org: org, unit: unit.id, teams: UnitTasksScope.teams(of: unit.id, in: tree))", "whether the budget tab is offered for a unit is known only after the teams under it have answered"),
        ("UnitsPage.swift", ".task(id: org) { await budgets?.budgets.refresh(org: org) }", "whether the budget tab is offered is known only after the node has answered for the org the page draws, and again for another org"),
        ("UnitsPage.swift", "actions: { one in NewTaskHeadAction(tickets: tickets, org: org, unit: one.id, tree: tree) }", "the head of the page holds the action that asks for a task, for the unit the page is of"),
        ("UnitPageView.swift", ".accessibilityLabel(Ja.NewTask.actionsLabel(unit.label))", "the actions of the head are a group named for the unit, in the web's words"),
        ("NewTaskHeadAction.swift", "guard tickets.canCreate, let answer = tickets.orgs.first(where: { $0.id == org })?.answer else { return [] }", "the action is drawn only once the owner's tickets are read and the node takes the kind: nothing stands in its place before"),
        ("NewTaskHeadAction.swift", "NewTask.teams(ofUnit: unit, in: tree, answer: answer)", "the places are those the unit's teams gave, never made up"),
        ("NewTaskHeadAction.swift", "if !teams.isEmpty {", "no icon without its action: a unit none of whose teams gave a place has no button"),
        ("NewTaskHeadAction.swift", "case .kept: isAsking = false case .cancelled: break case .failed(let words): failure = words", "the sheet closes when the request is kept, stays as it is when the confirmation was cancelled, and says why when it failed"),
        ("NewTaskHeadAction.swift", ".disabled(problem != nil || isSending)", "a title that cannot be sent is not sent, and a request in flight is not asked twice"),
        ("UnitBudgetTab.swift", "switch budgets.body(of: unit, in: org) {", "the tab draws what the store says of this unit in this org, never an amount of its own"),
        ("UnitBudgetTab.swift", "let rows = UnitSpend.breakdown(of: unit, in: tree, readings: readings)", "the breakdown is the model's: the unit itself and the units directly below it"),
        ("UnitBudgetTab.swift", "if total.differentWeeks == nil, !rows.isEmpty {", "amounts of different weeks are never drawn as shares of one total"),
        ("UnitBudgetTab.swift", "if !tree.childrenOf(unit).isEmpty, budgets.access(of: org) != .none {", "the allocation is drawn only for a unit with units below it, and only where the node gives the units' budgets"),
        ("UnitBudgetTab.swift", "if UnitSubscriptionsAccess.isShown(funding: funding.access(of: org), spend: spend.read(org: org, unit: unit)) {", "the subscriptions are told where the node offers them to the owner, and not for a unit that spent nothing"),
        ("UnitBudgetTab.swift", "UnitSubscriptions.nodes(of: unit, in: tree, funding: answer, now: Date())", "the nodes are those the unit's teams run on, and what each says of itself is the node's"),
        ("UnitBudgetTab.swift", "await funding.refresh(org: org)", "the funding is read again with the rest of the tab"),
        ("UnitBudgetTab.swift", "UnitBudgetChangeControls(change: change, budgets: budgets, org: org, unit: unit, tree: tree)", "the owner's controls stand under the weekly amounts, drawn only once the node has given them"),
        ("UnitBudgetTab.swift", "await change.refresh(org: org)", "what the root's node holds for the owner to sign is read again with the rest of the tab"),
        ("UnitBudgetChangeControls.swift", "if change.canChange(org: org), answer != nil {", "the controls are drawn only for the owner of the org's root key on a node that takes the change, and never before the budgets are read"),
        ("UnitBudgetChangeControls.swift", "ScrollView { content } .scrollDismissesKeyboard(.interactively) .presentationDetents([.medium, .large])", "the budget sheet scrolls, so that its buttons are reached at the largest text size with the number pad up, and a drag puts the pad away"),
        ("UnitBudgetChangeControls.swift", ".disabled(isWaiting)", "a second change is not sent while one waits for the signature"),
        ("UnitBudgetChangeControls.swift", "if parent != nil {", "the button is drawn only when the sheet can say what stands above the unit"),
        ("UnitBudgetChangeControls.swift", "let before = answer guard await change.send(org: org, unit: unit, value: value)", "the budgets the amounts are worked out from are those read before the change is sent, not after"),
        ("UnitBudgetChangeControls.swift", "exceeded = UnitBudgetExceeded.rows(named: receipt.answer.exceeded, changing: unit, to: value, in: tree, budgets: before)", "the units the node says the change leaves over their budget are told from the budgets read before the change"),
        ("UnitBudgetChangeControls.swift", "if !receipt.answer.isHeld { await budgets.refresh(org: org) }", "a change the node signed at once is read again; one that is held changes no amount"),
        ("UnitSubscriptionsView.swift", "case .cards(let cards): ForEach(cards) { SubscriptionCardView(card: $0, now: now) }", "a node is drawn as cards only when it was read"),
        ("UnitSubscriptionsView.swift", "case .unreachable: HStack(spacing: 8) { Text(Ja.UnitBudget.couldNotRead)", "a node that could not be reached says so, never as empty cards"),
        ("UnitSubscriptionsView.swift", "Button(action: onTryAgain) { Image(systemName: \"arrow.clockwise\") }", "an unreachable node can be read again"),
        ("UnitSubscriptionsView.swift", "ForEach(card.same) { one in Label(Ja.Funding.same(one.source, one.node), systemImage: \"link\")", "the same subscription is told on each card, as the node says it"),
        ("UnitSubscriptionsView.swift", "return isOtherNode ? Ja.Funding.resets(when) : Ja.Funding.resetsIn(when, JaFormat.remaining(until: window.resetsAt, now: now))", "another node's clock is not ours, so its reset has no time left said"),
        ("UnitSubscriptionsView.swift", "guard let threshold = window.threshold else { return [] } return [GaugeBar.Mark(fraction: Double(threshold) / 100,", "the line to watch is drawn where the node gives one"),
        ("UnitSubscriptionsView.swift", "if window.isStale { Text(Ja.Funding.stale(name))", "a reading from before the reset says nothing of the window now"),
        ("UnitBudgetTab.swift", "switch budgets.allocation(of: unit, in: tree, org: org) {", "the split among the units below is the model's, from the node's answer"),
        ("UnitAllocationView.swift", "if allocation.isExceeded, let cap = allocation.cap {", "more given than the unit has is told in a notice, in the node's word, and nothing is refused"),
        ("UnitAllocationView.swift", "end: \"\", showsScale: false, spoken: \"\\(row.label): \\(money(cap))\")", "a row's bar has no scale of its own: the bar above the rows, or the one scale under them, names the end"),
        ("UnitAllocationView.swift", "if allocation.drawsScaleUnderRows, !allocation.rows.isEmpty { GaugeScale(", "the one scale under the rows is drawn only where no bar above them names the end"),
        ("UnitBudgetTab.swift", "case .loading: UnitBudgetLoading()", "the amounts are bars while the first read is awaited"),
        ("UnitsPage.swift", "if let unit { UnitTasksTab(org: org, chart: chart, tree: tree, unit: unit.id, tickets: tickets, onSignInAgain: onSignInAgain, start: taskStart(for: unit.id, chart: chart)) }", "the tasks tab draws the unit's tasks from the owner's tickets, entered from a member's page where it was"),
        ("UnitTasksTab.swift", "case (let answer?, _): UnitTasksView(chart: chart, tree: tree, unit: unit, answer: answer, isWhole: !read.isStale, start: start, store: tickets)", "what was read is drawn, even when the last read failed"),
        ("UnitsPage.swift", "if let unit { UnitGoalTab(chart: chart, unit: unit.id, course: outcomes?.goalCourse(of: org) ?? .none, store: outcomes, org: org, plugins: pluginsScope(org: org, unit: unit.id, tree: tree)) }", "the goal tab draws the unit's targets from the chart and the owner's numbers beside them from the same read as the results tab, and none where the org is not read"),
        ("UnitsPage.swift", "isMarked: { plugins?.isMarked($0, in: org) == true },", "the tree marks a unit with \"!\" when the node says it is marked, and never by counting broken rules"),
        ("UnitsPage.swift", "plugins: pluginsScope(org: org, unit: unit.id, tree: tree),", "the 状態 tab draws the plugins of the unit"),
        ("UnitStateTab.swift", "if let plugins { UnitPluginPanels(store: plugins.store, org: plugins.org, unit: plugins.unit, label: plugins.label) }", "the plugin panels are drawn on the 状態 tab for the unit whose page it is"),
        ("UnitStateTab.swift", "if let custody { UnitTalkCustody(scope: custody) } Text(Ja.UnitState.title).font(.headline)", "who may write to the team is above 「いまの動き」"),
        ("UnitStateTab.swift", ".polling(id: custody?.org) { if let custody { await custody.store.refresh(org: custody.org) } }", "what waits for the root key is read again while the tab is open, and anew for another org"),
        ("UnitsPage.swift", "guard let custody = unitPage.talkCustody, let team = unit.team, store.orgs.contains(where: { $0.id == org && $0.isRoot }) else { return nil }", "who may write is offered only for a team, in an org whose root key this node holds"),
        ("UnitsPage.swift", "custody: custodyScope(org: org, unit: unit),", "the 状態 tab is given the team whose writers it says"),
        ("UnitTalkCustody.swift", "if standing != .hidden {", "nothing is drawn for a viewer who is not the owner or a node that does not take the change"),
        ("UnitTalkCustody.swift", "if was, !now { scope.onChartStale() }", "a change that stopped waiting reads the chart again, which says whether it was made"),
        ("UnitTalkCustody.swift", "if case .changed = answer { scope.onChartStale() }", "a change the key signed at once reads the chart again"),
        ("UnitGoalTab.swift", "case .empty: if rules.isEmpty { GoalEmpty() }", "a unit with no target that has rules to keep is not said to have no goal"),
        ("UnitGoalTab.swift", "if let plugins, !rules.isEmpty { PluginRulesSection(rules: rules, hasTargets: content != .empty, label: plugins.label) }", "the rules the unit's plugins keep are drawn on the 目標 tab, apart from the targets"),
        ("UnitTreeRows.swift", "if isMarked { RuleMark() }", "the mark is beside the name of a marked unit"),
        ("UnitGoalTab.swift", "if course == .failed { Text(Ja.UnitGoal.numbersUnread)", "numbers that could not be read are said once above the goals, and the targets stay"),
        ("UnitGoalTab.swift", ".polling { if let store, await store.goalCourse(of: org) != .none { await store.refresh() } }", "the owner's numbers are read again while the tab is open, and never asked for by a viewer the node refuses them to"),
        ("UnitGoalTab.swift", ".coveredWhenInactive()", "the owner's numbers are covered whenever the iPhone app is not in front"),
        ("UnitTasksTab.swift", "case (nil, let why?): FailedRegion(what: Ja.UnitTasks.what, why: why)", "an org whose read failed says so in the tab's own region"),
        ("UnitTasksTab.swift", "} else if let read = tickets.orgs.first(where: { $0.id == org }), read.isStale, let line = read.readNotice {", "tasks that are the earlier ones say so, with when they were read"),
        ("UnitTasksTab.swift", "if tickets.needsSignIn { VStack(alignment: .leading, spacing: 8) { Text(Ja.Desk.signInEnded)", "the sign-in line is drawn when the sign-in ended in the tickets' read"),
        ("UnitTasksTab.swift", "Button(Ja.Desk.signInAgain, action: onSignInAgain)", "a sign-in that ended in the tickets' read says so, with the way to sign in again"),
        ("UnitTasksTab.swift", "filters: Binding(get: { offered }, set: { filters = $0 })", "a narrowing no menu offers any more is not kept on"),
        ("UnitTasksTab.swift", "case (nil, nil): UnitTasksSkeleton()", "the tab is bars while its first read is awaited"),
        ("UnitTasksTab.swift", "let scoped = UnitTasksScope.tasks(of: answer, teams: UnitTasksScope.teams(of: unit, in: tree))", "the tasks are those of the teams under the unit"),
        ("UnitTasksTab.swift", "Text(\"・\" + (one.reason == nil ? Ja.UnitTasks.notNamed(label(of: one.team)) : Ja.UnitTasks.missing(label(of: one.team))))", "a team that did not answer is named, and the node's own words about it are never drawn after the sentence"),
        ("UnitTasksTab.swift", "if !scoped.unavailable.isEmpty { missing(scoped.unavailable) }", "a team that did not answer is named, never counted as having none"),
        ("UnitTasksTab.swift", "if scoped.unavailable.isEmpty { notice(Ja.UnitTasks.Empty.title, Ja.UnitTasks.Empty.text) }", "no tasks is said only when every team answered"),
        ("UnitTasksTab.swift", "ForEach(UnitTaskList.groups(of: tasks)) { TaskGroupView(group: $0, teamName: teamName) }", "the tasks are listed by state, each group's highest priority first"),
        ("UnitTasksTab.swift", "ProjectProgressSection(projects: projects, teamName: teamName, progress: store?.progress, org: org, teams: scoped.teams.map(\\.team))", "the projects are the bars of their progress where the node counts it for the owner, and their own list where it does not"),
        ("UnitTasksTab.swift", "await tickets.progress?.refresh(org: org)", "the progress is asked again with the tickets, while the tab is shown"),
        ("ProjectProgressView.swift", "case .plain: ProjectListView(projects: projects, teamName: teamName)", "a node without the capability, a viewer it is not for and a read not yet made get the list as it is, with no empty strip where the bars would be"),
        ("ProjectProgressView.swift", "answer.cut.filter { teams.contains($0) }", "only the teams of this unit are said to have been cut"),
        ("ProjectProgressView.swift", "ProjectProgressRows.rows(of: projects, answer: answer)", "the bars are the rows of the node's counts joined with the unit's own projects, and nothing the app counted"),
        ("UnitTasksTab.swift", "if (shown == .tasks ? tasks.isEmpty : projects.isEmpty) && filters.isNarrowing {", "a narrowing that matches nothing says so and gives the way back; an empty unit says it has none"),
        ("UnitTasksTab.swift", "if shown == .tasks && layout == .board && !(tasks.isEmpty && offered.isNarrowing) {", "the board is the tasks' layout only; a narrowing that matches nothing says so in its place"),
        ("UnitTasksTab.swift", "UnitTaskBoard(tasks: tasks, showDone: showDone, teamName: teamName)", "the board draws the narrowed tasks, and names a team only where tasks come from more than one"),
        ("UnitTasksTab.swift", "UnitTaskDetail.resolve(key: task.key, in: items.tasks, lastRead: task, isWhole: isWhole && answered)", "a task that the whole answer for its team no longer has closes the detail; while the team's read failed, it stays as it was last read"),
        ("UnitTasksTab.swift", "let made = UnitTaskItems.items(of: scoped.teams, copies: .merged)", "teams that read one board list an item once, whichever node each runs on: a project and a task are one row"),
        ("UnitTasksTab.swift", "UnitTaskItems.taskKey(in: made.tasks, key: $0.key)", "an address names a task by any team that lists it, and the row the tab marks is the one it draws"),
        ("UnitTasksTab.swift", "teamName: JaFormat.list(task.teams.map(label(of:)))", "the detail names every team that lists the task"),
        ("UnitTasksTab.swift", "scoped.unavailable.first { task.teams.contains($0.team) }", "a task none of whose teams answered says so above its properties"),
        ("UnitTasksTab.swift", "let answered = task.teams.contains { team in !scoped.unavailable.contains { $0.team == team } }", "a task is gone only when a team that lists it answered: a failed read of one team leaves the task as it was last read"),
        ("UnitTaskRows.swift", "TaskRow(task: task, teamName: teamName?(task.nearestTeam))", "a row of the list names the team nearest the task, so that the tag leaves the title its room"),
        ("UnitTaskRows.swift", "ProjectRow(project: project, teamName: teamName?(project.nearestTeam))", "a row of the projects names the team nearest the project"),
        ("UnitTaskBoard.swift", "BoardCard(task: task, teamName: teamName?(task.nearestTeam))", "a card of the board names the team nearest the task"),
        ("UnitTasksTab.swift", ".onChange(of: task) { _, now in opened = now }", "the detail keeps the task as it was last read, to stay as it was when a read fails"),
        ("UnitTasksTab.swift", "focusRequest = selected opened = nil", "the way back gives the focus to the row the detail came from"),
        ("UnitTaskRows.swift", "TaskTag(text: task.assigneeWords)", "the list says who holds a task in the words the detail and the board use"),
        ("UnitTaskBoard.swift", "TaskTag(text: task.assigneeWords)", "the board says who holds a task in the words the detail and the list use"),
        ("UnitTaskRows.swift", ".opensTask(task)", "a row of the list opens the task"),
        ("UnitTaskBoard.swift", ".opensTask(task)", "a card of the board opens the task"),
        ("UnitTaskDetailView.swift", ".accessibilityAddTraits(isSelected ? .isSelected : [])", "the open row carries the selected trait, not only a rule and a fill"),
        ("UnitTaskDetailView.swift", ".onChange(of: opening.focusRequest) { _, key in if key == task.key { isFocused = true } }", "the way back puts the screen reader's focus on the row it came from"),
        ("UnitTaskDetailView.swift", ".onAppear { isHeadingFocused = true }", "the heading of the detail takes the screen reader's focus when it opens"),
        ("UnitTaskDetailView.swift", "Text(Ja.UnitTasks.Detail.backTo(backName))", "the way back is named for where it goes: 「‹ タスク」 by default, the member where the task was opened from their page"),
        ("UnitTaskDetailView.swift", "if let unanswered {", "a team that did not answer is named above the properties while the detail shows what was last read"),
        ("UnitTaskRows.swift", ".opensProject(project)", "a row of the project list opens the project"),
        ("ProjectProgressView.swift", "Button { open(row.key) } label: {", "a bar of the progress has its way into the project, as the list's row has"),
        ("ProjectDetailView.swift", ".onAppear { isHeadingFocused = true }", "the heading of a project's detail takes the screen reader's focus when it opens"),
        ("ProjectDetailView.swift", "Text(Ja.UnitTasks.Detail.backTo(backName))", "the way back from a project is named for where it goes"),
        ("ProjectDetailView.swift", "if let unanswered {", "a team that did not answer is named above the project while the detail shows what was last read"),
        ("ProjectDetailView.swift", "PriorityControl(task: project.priorityTarget, current: current, org: priority.org, store: priority.store)", "the priority of a project is decided where a task's is, as a ticket of its own"),
        ("ProjectDetailView.swift", "ForEach(UnitTaskList.groups(of: detail.tasks)) { TaskGroupView(group: $0, teamName: teamNameOf) }", "the tasks of a project are in groups by state, the finished ones folded, as the list has them"),
        ("ProjectAimView.swift", ".task { await source.store.refresh(org: source.org) }", "the aim is read when the detail of a project is shown"),
        ("ProjectAimView.swift", "aims(ProjectAims.aims(of: project.epic.ticket.rawRef, team: project.team, definition: definition, chart: source.chart))", "the aims are those of the project's own reference in the team's plan, with the targets of the chart"),
        ("ProjectAimView.swift", "case .failed(let reason):", "an aim that could not be read says so with the reason, and is never \"no aim\""),
        ("ProjectAimView.swift", "Button(Ja.UnitTasks.Detail.readAgain) { Task { await source.store.reload(org: source.org) } }", "a read that failed has its way to read again"),
        ("ProjectDetailView.swift", "if let aim { ProjectAimRow(project: project, teamName: teamName, source: aim) }", "the aim is the last line of a project's properties, as the web's"),
        ("UnitTasksTab.swift", "aim: store?.aims.map { AimSource(org: org, chart: chart, store: $0, isTeamsPage: unit == project.team) }", "a project's aim says \"this unit\" only on the page of the unit of its own team"),
        ("UnitTasksTab.swift", "return UnitProjectDetail.resolve(key: project.key, in: items.projects, lastRead: project, isWhole: isWhole && answered)", "a project that a whole new read no longer has closes its detail; one whose team did not answer stays as it was last read"),
        ("UnitTasksTab.swift", "backName: start?.backName ?? (openedProject == nil ? Ja.UnitTasks.Detail.back : Ja.UnitTasks.Detail.project)", "a task opened from a project goes back to it, and the way back is named for it"),
        ("UnitTaskBoard.swift", "let columns = UnitTaskList.columns(of: tasks, showDone: showDone)", "the columns are the model's: the four states, the finished ones when asked for"),
        ("UnitTaskBoard.swift", "let shown = column.tasks.prefix(UnitTaskList.boardMost)", "a column shows the most the model says, and counts the rest"),
        ("UnitTaskBoard.swift", "Text(Ja.UnitTasks.Board.more(JaFormat.integer(rest)))", "the items a column does not show are counted, never dropped silently"),
        ("UnitTaskBoard.swift", "if isScrolling { ScrollView { cards.padding(.bottom, Theme.gutter) } } else { cards }", "a column scrolls on its own, its head stays, and its last item scrolls clear of the bottom"),
        ("UnitTaskBoard.swift", ".accessibilityElement(children: .contain)", "a column is one container, its head first"),
        ("UnitTaskRows.swift", "_isOpen = State(initialValue: group.state != .done)", "the finished tasks start folded: what is still to do comes first"),
        ("UnitTaskRows.swift", "ForEach(Array(group.tasks.prefix(page.visible).enumerated()), id: \\.element.key)", "a group shows a page of its rows at a time"),
        ("UnitTaskRows.swift", "{ asked += UnitTaskItems.page }", "each ask for more adds one page of rows"),
        ("UnitTaskRows.swift", "ForEach(UnitTaskList.rows(of: projects)) { project in", "the projects are by state, then priority"),
        ("UnitTaskRows.swift", "let (done, total) = UnitTaskItems.progress(of: project)", "a project shows how many of its tasks are done, out of all of them"),
        ("UnitTasksTab.swift", "Button(Ja.UnitTasks.Filters.remove) { filters = .none } .font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor)", "the button that takes the narrowings off is the size and colour of the choices beside it"),
        ("UnitTasksTab.swift", ".overlay(Theme.controlCorner.stroke(Theme.hairline, lineWidth: 1))", "the placeholder of a switch has the corner of a control"),
        ("UnitTaskRows.swift", ".overlay(Theme.controlCorner.stroke(Theme.hairline, lineWidth: 1))", "a tag has the corner of a control"),
        ("UnitTasksTab.swift", "let teamName: ((String) -> String)? = scoped.teams.count > 1 ?", "the team is named on a row only where tasks come from more than one team"),
        ("UnitsPage.swift", "let teams = UnitSubtree.teamsUnder(unit.id, org: org, in: tree)", "the state tab tells the teams of the unit and of the units under it"),
        ("UnitsPage.swift", "participants: UnitParticipants.make(teams: teams) { store.teamRead(org: $0.org, team: $0.team) }", "what is known of each team is what the store knows of it, never a guess"),
        ("UnitsPage.swift", "onTryAgain: { Task { await store.refresh() } }", "a team that could not be read can be read again at once"),
        ("UnitsPage.swift", "guard let link = toOpen.wrappedValue, store.orgs.contains(where: { $0.id == link.org }) else { return }", "a link is taken only for an org the node says the account has"),
        ("UnitsPage.swift", "orgID = link.org opened = nil selected = link.unit", "a link chooses its org and its unit, and closes the page of a member that was open"),
        ("UnitsPage.swift", "store.askForChartIfNeeded(of: link.org) toOpen.wrappedValue = nil", "the org's tree is read when it was not, and the link is let go once taken"),
        ("UnitsPage.swift", ".onChange(of: org) { _, now in lastLeft = nil opened = nil heldStart = nil if requested?.org != now { selected = nil } }", "the org a link chose keeps the unit the link chose, and no member's page is carried to another org"),
        ("UnitsPage.swift", "onSelect: { choose($0) },", "choosing a unit goes through the one place that closes what a member's page opened"),
        ("UnitsPage.swift", "private func choose(_ unit: String) { opened = nil heldStart = nil selected = unit }", "choosing a unit closes the page of a member that was open beside the tree, and what was opened from it"),
        ("UnitsPage.swift", ".polling { if held != .hidden { await tickets.refresh() } }", "the page of a member asks for the tickets again while it shows the tasks they hold"),
        ("UnitsPage.swift", "onOpenTask: { openHeld(team: $0.team, task: $0, filters: .none, tree: tree) },", "a held task opens in the tasks tab of its team"),
        ("UnitsPage.swift", "onOpenBacklog: { openHeld(team: $0.team, task: nil, filters: TaskFilters(assignee: .only($0.name)), tree: tree) },", "the backlog link opens the team's tab narrowed to the name their team gives the member"),
        ("UnitsPage.swift", "places: member.map { MemberPlaces.of($0, in: chart) }, onOpenUnit: { openUnit($0, isSplit: isSplit) }", "the member's page names the units they are in from the chart, and a unit opens its page over it on a phone and in its place beside the tree"),
        ("UnitsPage.swift", "permissions: member.map { MemberPermissions.of($0, isViewer: chart.viewer == $0.id, isRootNode: store.orgs.first { $0.id == org }?.isRoot == true) },", "the viewer's own page is the member whose id the chart names as the viewer, and the root key is on this node only where the org says so: an org not read claims nothing"),
        ("MemberPageView.swift", "if let permissions, !permissions.isEmpty {", "a member the chart does not have, or of a kind not known, has no section of permissions"),
        ("MemberPageView.swift", "if let places, !places.isEmpty {", "a member in no unit has no section of places, never an empty heading"),
        ("MemberPageView.swift", "Button { onOpenUnit(place.unit) } label: {", "each unit of the member's places opens that unit's page"),
        ("UnitsPage.swift", "return TaskStart(task: from.task, filters: from.filters, backName: member.label, onLeave: leaveTasks)", "the way back of a task opened from a member's page is named for the member and leaves to their page"),
        ("UnitTasksTab.swift", "if let from = start { start = nil from.onLeave() }", "a detail entered from a member's page goes back to it, once"),
        ("UnitsPage.swift", "onOpenMember: { heldStart = nil; opened = OpenedMember(id: $0.member.id, place: $0.place) },", "a member row opens that member's page, remembering the place of the tree it was opened from"),
        ("UnitsPage.swift", "MemberPage.of($0, in: chart, snapshots: store.snapshots(of: org), isReadingStates: store.isReadingStates(of: org))", "the member's page says what the teams' views say, and is a bar while they are read"),
        ("UnitsPage.swift", "onTalk: { self.open($0) }, now: page.map { MemberNow.of($0, in: chart, reads: store.teamReads(of: org)) }, onOpenRequest: onOpenRequest, onOpenInbox: onOpenInbox", "the request that holds a member up opens in the inbox, the agent's conversation in the talk, and what the member is doing now is read from how the teams stand"),
        ("UnitTreeRows.swift", "Button(action: onOpen) {", "a member's name is a button that opens their page"),
        ("UnitsPage.swift", "case .loading, nil: UnitsLoadingView()", "the tree is loading until the node answers, never empty"),
        ("UnitsPage.swift", "case .failed(let reason): FailedRegion(what: Ja.OrgUnits.what,", "a failed read says so in its own region"),
        ("UnitsPage.swift", "geometry.size.width >= Self.splitFrom", "whether the page stands beside the tree is read from the layout pass, never from a state set after it"),
        ("UnitsPage.swift", "page(unit).navigationTitle(unit?.label ?? Ja.OrgUnits.Page.back) .environment(\\.isUnitPageStacked, true)", "on a phone the unit's page is a pushed screen, and a task and a project of its タスク tab are pushed over it"),
        ("UnitTasksTab.swift", "switch stack.placement { case .inTab: inTab case .pushed: pushed }", "the tab draws a detail in its place or pushes it, as the model says"),
        ("UnitTasksTab.swift", ".navigationDestination(isPresented: Binding(get: { stack.pushesProject }, set: { if !$0 { closeProject() } }))", "a project is a pushed screen, and popping it is its way back"),
        ("UnitTasksTab.swift", ".navigationDestination(isPresented: Binding(get: { stack.pushesTaskOverProject }, set: { if !$0 { close() } })) { pushedTask }", "a task opened from a project is pushed over the project, so one step back is the project"),
        ("UnitTasksTab.swift", ".navigationDestination(isPresented: Binding(get: { stack.pushesTaskOverList }, set: { if !$0 { close() } })) { pushedTask }", "a task opened from the list is pushed over it, and the bar's back and the swipe return to the list with the task marked"),
        ("UnitTasksTab.swift", "private var taskWayBack: (() -> Void)? { guard stack.hasWayBackInPage else { return nil } return { close() } }", "a pushed task has no way back of its own beside the bar's"),
        ("UnitTasksTab.swift", "private var projectWayBack: (() -> Void)? { guard stack.hasWayBackInPage else { return nil } return { closeProject() } }", "a pushed project has no way back of its own beside the bar's"),
        ("UnitTaskDetailView.swift", "if let onBack { Button(action: onBack) {", "the task's own way back is drawn only where it is given"),
        ("ProjectDetailView.swift", "if let onBack { Button(action: onBack) {", "the project's own way back is drawn only where it is given"),
        ("UnitsPage.swift", "static let splitFrom: CGFloat = Theme.splitFrom", "the page stands beside the tree from the width a list and its page share (720 points)"),
        ("UnitsPage.swift", "tree.navigationDestination(isPresented:", "on a phone the page is pushed over the tree"),
        ("UnitsPage.swift", "UnitSearchPanel(chart: chart, tree: tree, onOpen: { open($0, org: org, tree: tree) })", "the tree is searched, and a match is handed to the page"),
        ("UnitsPage.swift", "folded[org] = shown.folded limits[org] = shown.limits", "a match is made a row of the tree before it is opened: its units unfolded and showing every child"),
        ("UnitsPage.swift", "case .member(let id, let place): heldStart = nil opened = OpenedMember(id: id, place: place)", "a member that was found opens their page from the place whose rows they are in"),
        ("UnitTreeView.swift", ".background(alignment: .leading) { UnitGuides(depth: row.depth) }", "each row has a hairline for each level above it"),
        ("UnitSearchPanel.swift", "if isSearching { results } else { content }", "while words are in the field the matches take the tree's place"),
        ("UnitSearchPanel.swift", "query = \"\" onOpen(hit)", "choosing a match clears the words and opens it"),
        ("UnitPageView.swift", "if !crumbs.isEmpty { UnitCrumbsRow(crumbs: crumbs, onOpen: onOpenUnit) }", "the crumbs over the unit's name open the units above it"),
        ("UnitPageView.swift", "if !isStacked { ExpandableTitle(text: unit.label, font: .title3.weight(.semibold)) }", "on a phone the bar says the name and the page does not say it again"),
        ("UnitPageView.swift", "Button { onOpenHead(head) } label: {", "the head is a button that opens their page"),
        ("UnitsPage.swift", "crumbs: crumbs(of: unit, in: tree), onOpenUnit: { choose($0) }, onOpenHead: { openHead($0, of: unit) },", "the page is given the crumbs of its unit and what they and the head open"),
        ("UnitsPage.swift", "heldStart = nil opened = OpenedMember(id: head.id, place: unit.id)", "the head's page opens as a member's does from the tree, and its way back leads to this unit"),
        ("UnitsPage.swift", "member.navigationDestination(isPresented: Binding(get: { stack.pushesUnitOverMember }, set: { closeUnit($0) })) { unitScreen }", "a unit or a task opened from a member's page is pushed over it, and back uncovers it"),
        ("UnitsPage.swift", ".navigationDestination(isPresented: Binding(get: { stack.pushesUnitOverTree }, set: { closeUnit($0) })) { unitScreen }", "a unit chosen in the tree is pushed over the tree"),
        ("UnitsPage.swift", "onOpenUnit: { openUnit($0, isSplit: isSplit) }", "a unit opened from a member's page is pushed over it on a phone and takes its place beside the tree"),
        ("UnitTreeView.swift", "shift = CGFloat(UnitLayout.shift(depth: row.depth, indent: Double(Self.indent)))", "the tree slides left by the model's shift for the row being read"),
        ("UnitTreeView.swift", "UnitLayout.stack(of: path(of: reading.unit, isOnItsUnitsWay: reading.isOnItsUnitsWay))", "the units above the row at the top are the model's stack"),
        ("UnitTreeView.swift", "let first = UnitLayout.firstVisible(", "the row at the top is the model's first visible one"),
        ("UnitTreeView.swift", "Ja.OrgUnits.moreAbove(above.hidden)", "the levels above the stack are counted"),
        ("UnitParticipantsView.swift", "if let mark = row.person.state.mark { MarkedIcon(name: name, state: mark) }", "a participant's mark is the state the team gave, and one with none has no mark"),
        ("UnitParticipantsView.swift", "if participants.isReading { SkeletonLines(lines: 4) }", "while a team is read its place in the lanes is a bar, never nobody"),
        ("UnitParticipantsView.swift", "} else if participants.lanes.isEmpty, participants.isComplete { Text(Ja.UnitParticipants.none)", "a unit with no participant says so only once every team has answered"),
        ("UnitParticipantsView.swift", "if let notices = TeamNotices.of(participants.teams, now: Date()) { TeamNoticesView(notices: notices, onTryAgain: onTryAgain) }", "the teams that failed or are shown as a copy are said above the lanes"),
        ("UnitParticipantsView.swift", "Button(Ja.Talk.readAgain, action: onTryAgain)", "the notices have one way to read the teams again"),
        ("UnitTreeRows.swift", "if let state = member.state { MarkedIcon(name: name, state: state.mark)", "a dot is drawn only for a state the teams gave"),
        ("UnitTreeRows.swift", "} else if isReadingStates {", "a state that is not there yet is a placeholder only while the teams are read"),
        ("UnitTreeRows.swift", "if let agent = member.talk { TalkToButton(agentLabel: member.member.label) { onTalk(agent) } }", "the talk bubble is only for an agent the node lists a conversation for, and it opens that agent's conversation"),
        ("UnitTreeRows.swift", "if depth >= UnitLayout.saysLevelFrom {", "a deep row says its level, since the steps no longer do"),
        ("UnitTreeRows.swift", "case .unknown: Color.clear.frame(width: 20, height: 20)", "a member of a kind this app does not know is not taken for a person"),
        ("UnitTreeView.swift", ".frame(maxWidth: .infinity, alignment: .leading) .contentShape(Rectangle()) } .buttonStyle(.plain)", "a line of the pinned stack is touched along its whole width, not only on its words"),
        ("UnitTreeRows.swift", ".contentShape(ReachLeft(by: Self.foldReach))", "the fold's touch grows to a target's width to the left, so that a near miss does not open the unit"),
        ("UnitTreeRows.swift", ".frame(minHeight: Theme.minTarget) .contentShape(Rectangle()) } .buttonStyle(.plain) .accessibilityAddTraits(.isLink)", "a member's name is a target of 44 points"),
        ("UnitTreeRows.swift", ".padding(.trailing, Theme.rowInset) .frame(minHeight: Theme.minTarget)", "a member's row is as high as a target"),
        ("MemberPageView.swift", ".frame(minHeight: Theme.minTarget, alignment: .leading).contentShape(Rectangle())", "a unit of the member's places is a target of 44 points"),
        ("MemberPageView.swift", ".frame(minHeight: Theme.minTarget) .contentShape(Rectangle())", "a held task of the member is a target of 44 points"),
    ]

    @Test("every line that draws the tree from the model's rows is there")
    func linesAreThere() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("a seat's row opens nothing")
    func seatsOpenNothing() throws {
        let code = try Self.code("UnitSeatViews.swift")
        for forbidden in ["Button", "onTapGesture", "NavigationLink"] {
            #expect(!code.contains(forbidden), "UnitSeatViews.swift has \(forbidden): a seat has no page")
        }
    }

    @Test("a row of a person or an agent carries no role or affiliation tag, as on the web")
    func noRoleTags() throws {
        for file in ["UnitTreeRows.swift", "UnitTreeView.swift", "UnitsPage.swift"] {
            let code = try Self.code(file)
            for forbidden in ["Tag(", "member.isLead", "member.isCopy", "\"責任者\"", "\"兼務\""] {
                #expect(!code.contains(forbidden), "\(file) draws \(forbidden): the head of a place is only its first row")
            }
        }
    }

    @Test("the plugin panels come first on the 状態 tab, above the participants, as on the web")
    func panelsAboveParticipants() throws {
        let code = try Self.code("UnitStateTab.swift")
        let panels = try #require(code.range(of: "UnitPluginPanels(")?.lowerBound)
        let participants = try #require(code.range(of: "UnitParticipantsView(")?.lowerBound)
        #expect(panels < participants)
    }

    @Test("no state stands in for one the node did not give, and no zero for a count the node did not")
    func noStandIns() throws {
        for file in ["UnitsPage.swift", "UnitTreeView.swift", "UnitTreeRows.swift", "UnitSeatViews.swift", "UnitStateTab.swift", "UnitParticipantsView.swift", "UnitTasksTab.swift", "UnitTaskRows.swift", "UnitTaskBoard.swift", "UnitTaskDetailView.swift", "TaskIcons.swift"] {
            let code = try Self.code(file)
            // The geometry of the tree's scrolling is not a value of the node, so `UnitTreeView` may default a measure to 0.
            let banned = ["?? .idle", "?? .working", "?? .away"] + (file == "UnitTreeView.swift" ? [] : ["?? 0", "|| 0"])
            for forbidden in banned {
                #expect(!code.contains(forbidden), "\(file) has \(forbidden)")
            }
        }
    }
}
