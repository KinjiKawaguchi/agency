import Foundation
import Testing

/// The chart is one recursive view: a tap on a node roots it there, the way back is a breadcrumb, and the screens a team is reached from are links on its heading. The
/// rules are tested in `AgencyModel`; the lines that connect them to a tap are in SwiftUI and app files that no test here compiles. A line that is
/// missing leaves a node that does nothing when tapped, or a team whose pages cannot be reached, and nothing else fails, so the source is read here, as
/// `TicketsScreenGuardTests` does.
@Suite("The app wires the chart's focus")
struct ChartFocusGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onGo: { store.go(to: $0) }", "a tap on a node roots the chart there"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onOpenCrumb: { store.open($0) }", "a step of the breadcrumb is a way back up"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "crumbs: store.crumbs, isFocusMissing: store.isFocusMissing", "the screen is given where the viewer is, and whether the node is the org's"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "if !crumbs.isEmpty { ChartCrumbsView(crumbs: crumbs, onOpen: onOpenCrumb) }", "the breadcrumb is drawn"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "ChartNoSuchFocusView { selected.map { onGo?(ChartTarget(org: $0)) } }", "a node the org does not have is said, with the way back to the org"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "OrgChartRowView(row: row, screenLinks: screenLinks, org: selected, onGo: onGo)", "a row of the definition's chart roots the chart at its node, and the focused team's box has its pages"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onFocus: onGo.flatMap { go in org.map { org in { go(ChartTarget(org: org, focus: .unit($0))) } } }", "a unit of the chart of people roots the chart at it, in the chart of one org and in each org of every org"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "chartOf: { OrgChartContent.OrgChart(state: store.chartState(of: $0), drawing: store.drawing(of: $0)) },", "every org in units is drawn from its own chart in the chart of every org"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "if case .chart(let org) = row.content { orgChart(of: org).padding(.leading, CGFloat(row.depth) * 14) }", "the place of an org's chart in the rows is where its chart is drawn"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "screenLinks: screenLinks, org: selected,", "the chart of people is given the pages of the focused team, and the org they are of"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "Button { onFocus(area.unit.id) } label: { content }", "the name and the text of a unit root the chart at it"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "Button { onToggleFold?(area.unit.id) } label: { chevron.contentShape(Rectangle()) }", "the chevron alone folds the unit"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "guard text.isTeam, let screenLinks, let org, let unit = drawing.root.unit else { return nil } return ChartScreenLinksView(links: screenLinks, scope: TeamScope(org: org, team: unit.id))", "the links to the screens are on the heading of the team the chart is rooted at, and say which team and org they are of"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.everything(Ja.Tabs.people), action: links.openPeople)", "the participants' link says it is all of them: the page is not scoped to the team"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.ofTeam(Ja.Tabs.desk)) { links.openDesk(scope) }", "the desk link opens the desk on the team, and says so"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.ofOrg(Ja.Tabs.results)) { links.openResults(scope.org) }", "the results link opens the evaluation of the team's org, and says so"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", ".accessibilityLabel(Ja.OrgChart.teamPages)", "the group is the team's pages"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "TeamBox(node: node, onOpen: go)", "a team's box in a list roots the chart at the team"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "TeamBox(node: node, onOpen: nil) if let screenLinks, let org { ChartScreenLinksView(links: screenLinks, scope: TeamScope(org: org, team: node.place.id)) }", "the box of the focused team goes nowhere and has the links to the screens"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "return Tappable(action: go) { content }", "an org and a department of a list root the chart at themselves"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "ChartScreenLinks(openPeople: { page = .people }, openDesk: onOpenTeamDesk, openResults: onOpenOrgResults)", "the pages of a team: its participants and their work on the participants' page, its requests on the desk of that team, the results of its org"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "OrgChartPage(store: orgChart, talk: talkEntry, screenLinks: screenLinks,", "the chart is given them"),
        ("Shared/Shell/ShellScreen.swift", "onOpenOrgResults: { model.router.openResults(of: $0) }", "the results are the results page of the organization, on the org"),
        ("Shared/Shell/ShellScreen.swift", "onOpenTeamDesk: { model.router.openDesk(on: $0) }", "the requests are the desk, on the team"),
        ("Shared/Shell/ShellScreen.swift", "scope: Bindable(model.router).deskScope,", "the desk is given the team it is asked to show"),
        ("Shared/Shell/ShellScreen.swift", "orgToOpen: Bindable(model.router).resultsOrg,", "the results are given the org they are asked to open on"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "DeskScopeLine(scope: store.scope(scope), onShowAll: { scope = nil })", "the desk says that it shows one team, or that the account has none such, and has the way back to every team"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "items: store.scopedItems(scope), signatures: store.scopedSignatures(scope),", "the pile and the changes to sign are the team's when the desk is asked for one"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "situation: store.scopedSituation(scope), now: Date()", "the sentence over the pile counts the team's, when the desk is asked for one"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "skipsNext = false sheet = .confirm(reply) } else { Task { await send(reply) } }", "a decision is confirmed first when the owner has not turned the confirmation off, and sent at once when they have"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if skipsNext { store.confirmation.set(isRequired: false) }", "the checkbox of the confirmation turns it off"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "Task { await send(reply) } }, onCancel: { sheet = nil }", "the confirmation sends what it showed, and can be given up"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".sheet(item: $sheet) { sheetContent($0) }", "the confirmation and the box are sheets"),
        ("Shared/Native/SettingsEntry.swift", "Binding(get: { confirmation.isRequired }, set: { confirmation.set(isRequired: $0) })", "the settings' row is the same value as the checkbox"),
        ("Shared/Shell/ShellScreen.swift", "confirmation: session.desk.confirmation,", "the settings are given the desk's confirmation"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "let layout = InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact) if layout.isSplit {", "the settings follow the width and the size class, as the inbox does, never the device"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "SettingsRowView(row: row, value: values.text(of: row), isSelected: row == selected) { open(row) }", "a row says its value from the model and is marked when it is the open one"),
        ("Shared/Native/SettingsEntry.swift", "open: $open) { row in detail(row) }", "the settings entry is the screen of rows, with no sheet to close"),
        ("Shared/Native/SettingsEntry.swift", "SettingsSpeed(nodeSpeed?.answers[1])", "the speed row says the median of the last day, from what the node answered for it"),
        ("Shared/Native/SettingsEntry.swift", "SettingsGroups.offering(speed: nodeSpeed)", "the speed row is the owner's: left out when the node refuses it, and when there is none (the rule is the model's)"),
        ("Shared/Native/SettingsEntry.swift", ".task { await readSpeed() }", "the node is asked for the speed once the settings open"),
        ("Shared/Native/SettingsEntry.swift", "await nodeSpeed.refresh(days: 1)", "the last day is read for the row without choosing it: the evaluation's period stays the owner's"),
        ("Shared/Native/SettingsEntry.swift", "deviceCount: devices.flatMap { $0.isLoaded ? $0.rows.count : nil }", "the count of devices is said only once the list is read"),
        ("Shared/Native/SettingsEntry.swift", "Text(confirmation.isRequired ? Ja.Settings.confirmShown : Ja.Settings.confirmHidden)", "the confirmation's screen says what the switch does now"),
        ("Shared/Shell/ShellScreen.swift", "open: Binding(get: { model.router.settings ?? SettingsOpen() }, set: { model.router.settings = $0 })", "the settings' open row is the router's, so that a banner or a tapped notification opens the devices row"),
        ("Shared/Shell/ShellScreen.swift", "devicesRow: AnyView(DevicesRow(model: model, session: session))", "the devices are a row of the settings, with the app's state of this device's key"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) }))", "the stack of one column is derived from the one open row, so a change of width carries it over"),
        ("Shared/Native/NativeSession.swift", "signInAgain: SignInAgain(renew: { await renewal.run() }, renewedTokenRefused: { token in await renewal.renewedTokenRefused(token) })", "the desk's client runs the Access sign-in again when the node says to, and sends the request once more"),
        ("Shared/Access/SignInRenewal.swift", "if tokens.current()?.value == token { tokens.clear() }", "a token the node refused after a sign-in made it is forgotten: nothing opens the sign-in again by itself"),
        ("Shared/Access/SignInRenewal.swift", "if outcome != .signedIn { tokens.clear() }", "a sign-in that makes no token forgets the token the node refused, so that it is not sent again"),
        ("Shared/Access/SignInRenewal.swift", "if let running { return await running.value }", "the requests that wait for the sign-in share one, not one for each read"),
        ("Shared/Native/SettingsEntry.swift", "case .devices: devicesRow", "the devices row is the devices' own screen, with its cards and the way to make this device's key again"),
        ("Shared/Native/NativeSession.swift", "confirmation: DecisionConfirmation(storage: DecisionConfirmationDefaults())", "the desk keeps the choice on this device"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { return }", "nothing is signed on an explanation the owner has not been shown"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if store.confirmation.isRequired || watch?.isConfirmationForced == true { watch?.confirmationShown()", "the first decision after a replaced explanation is confirmed whatever the setting says"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".onChange(of: isHeld) { _, held in if held { sheet = nil } }", "a replaced explanation closes every sheet, the confirmation too"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { sheet = nil; return } if skipsNext { store.confirmation.set(isRequired: false) }", "the confirmation does not send while the explanation is held, whatever the sheet says"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { return } let pile = store.items", "nothing is signed on an unread explanation, whichever way the signing was reached"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "showsExplanation: store.listsRichRequests", "the explanation is drawn only for a node that lists richRequests"),
        ("Shared/Native/NativeSession.swift", "desk.nodeSaid(nodeAbout)", "what the node says of itself decides whether the explanations it serves are drawn"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onReadExplanation: { watch?.acknowledge(now: store.explanation(of: item)) }", "the owner can say they have read a replaced explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".task(id: \"\\(itemID)|\\(store.listsRichRequests)\") { watch = ExplanationWatch(seeing: store.explanation(of: item)) }", "the explanation shown at the opening is the one decisions are made on"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "isDeviceChecked: isDeviceChecked, isStatic: isStatic, isHeld: isExplanationChanged,", "the box that sends waits while the explanation is replaced"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if isExplanationChanged { ExplanationChangedNotice(onRead: onReadExplanation) }", "a replaced explanation is said above the box"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "} else if !post.text.isEmpty { AuthoredText(text: post.text).font(.body).wrapping() }", "the first post draws the text of the request when it has no explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "Text(Ja.InboxItem.blocked(item.blockedPeople.count))", "a request says how many members cannot go on until it is decided"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if showsExplanation, let explanation = request.explanation { ExplanationView(explanation: explanation, author: post.who, columns: layout.isSplit ? 2 : 1) } else if !post.text.isEmpty {", "the first explanation is what the author wrote in parts when the node served it, and context otherwise"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "layout: layout, showsAnswer: showsAnswer,", "the open request knows the layout, so that the parts of an explanation stand two to a row when it is wide"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "decided: store.decidedRows", "what the owner decided is a row of the inbox at once, kept on this device or listed by the node"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "onSendAgain: { id in Task { await store.outbox.sendAgain(id) } }, onDiscard: { id in store.discardDecision(id) }", "a decision that did not get through can be sent again and discarded"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "DecidedRowsView(rows: DecidedRows.visible(shownRecent, isFolded: isFolded(.recent)), failure: recentFailure, now: now, onSendAgain: onSendAgain, onDiscard: onDiscard, words: query.words)", "the rows of what was decided are drawn with their buttons"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canSendAgain { Button(Ja.InboxItem.resend) { onSendAgain(row.id) }", "a row that did not get through has the button that sends it again"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canDiscard { Text(Ja.InboxItem.decidedRefused)", "a refusal for good says that the node refused the decision, not that it could not be reached"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "} else if let waiting = row.waitingLine(at: now) { Text(waiting)", "a row that is sent again by itself says when, and says nothing of a button it has not got"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canDiscard { Text(Ja.InboxItem.discardNote)", "a refusal for good says what discarding does"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canDiscard { Button(Ja.InboxItem.discard, role: .destructive) { onDiscard(row.id) }", "a row refused for good has the button that discards it"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "private var shownRecent: [DecidedRow] { DecidedRows.shown(decided, filter: filter, query: query) }", "the rows left follow the rule of the model, which never hides a decision that did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if !isFolded(.recent) || shownRecent.contains(where: \\.isFailed) {", "a folded group is still drawn when a decision in it did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "rows: DecidedRows.visible(shownRecent, isFolded: isFolded(.recent))", "a folded group still draws what did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "list.presentation(decidedCount: shownRecent.count, hasFailedDecision: shownRecent.contains(where: \\.isFailed), hasDecidedFailure: recentFailure != nil)", "what is drawn below the groups follows the rule of the model"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", ".disabled(query.isSearching)", "a heading cannot be tapped while every group is open for a search"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if presentation.showsDecided { recentSection }", "the decisions made lately are drawn when the rule says so"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if presentation.isNothing { nothing(list) }", "nothing shown says so"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "preference(key: DecideBoxBottomKey.self, value: box.frame(in: .named(Self.scrollSpace)).maxY) }) } posts", "the box to decide is above the posts, so that nothing has to be scrolled past to decide"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", ".id(Self.firstPostID)", "the first explanation can be scrolled to"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onJumpToFirst: { withAnimation { proxy.scrollTo(RequestDetail.firstPostID, anchor: .top) } }", "a long exchange has a way to its first explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".onPreferenceChange(DecideBoxBottomKey.self) { boxBottom = $0 }", "the screen knows where the box to decide is"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "DecideBar.isShown(item: item, boxBottom: boxBottom)", "the bar is shown while the box is out of sight"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "DecideBarView(bar: DecideBar(item: item, draft: store.draft(for: itemID)), isHeld: isHeld) { sheet = .box }", "the bar opens the box in a sheet"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "ToolbarItem(placement: .cancellationAction) { Button(Ja.InboxItem.close) { sheet = nil } }", "the sheet can be closed, where a way to give up goes"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".sheet(item: $sheet) { sheetContent($0) }", "the one sheet holds the box to decide or the confirmation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "sheet = nil onMoveOn(Desk.next(after: itemID, in: pile))", "the sheet closes when the decision is kept, and the next request opens"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".presentationDetents([.large])", "the sheet of the box is as tall as it can be, so that the box is in reach with the keyboard up"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "Text(InboxSummary(situation: situation, signatures: signatures.count).sentence)", "the sentence over the inbox counts the requests and the changes to sign it shows"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "IconButton(name: .filter) { isFilterOpen.toggle() }", "the filter is an icon that opens the choices"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", ".foregroundStyle(query.chosenCount > 0 ? Color.primary : Color.secondary)", "the filter icon is darker while a place or a drafter narrows the list"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "IconButton(name: .search, action: toggleSearch)", "the search is an icon that opens the field"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "Button { query.drop(condition) } label:", "a chip takes its condition off"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "Icon(.close, size: 14)", "a chip closes with the set's close icon, not a typed cross"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "InboxFilterBand(query: $controller.query,", "the pile draws the band"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "Ago.text(from: InboxCardWords.lastMoved(item).date, now: now)", "a card says when its request last moved"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "InboxCardWords.line(of: item)", "a card says who drafted it and who waits"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", ".accessibilityValue(unreadReplies > 0 ? Ja.Inbox.newReplyMark : \"\")", "a screen reader is told of a new reply, as the dot tells the eye"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "if let line = InboxCardWords.answerLine(of: item) {", "a card says whom the viewer answers for, when it is a seat or an outside party"),
        ("AgencyKit/Sources/AgencyUI/Results/ResultsScreen.swift", ".onChange(of: orgToOpen, initial: true) { _, org in guard let org else { return } orgToOpen = nil page = .evaluation Task { await evaluation.open(org: org) } }", "the results open the evaluation on the org a link asked for, once, in a task of their own that clearing the route does not cancel"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "private var isRead: Bool { store.hasAnswer && store.scope(scope) != .reading }", "a desk asked for one team draws its loading state, not another team's requests, until that team is known"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if isRead { pile(part: .all) } else if isLoading { InboxSkeleton() }", "one column draws the inbox, or its loading state"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact)", "the layout follows the width the desk has and its size class, not the device"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if layout.isSplit { split(layout) } else { phone }", "a wide window has the list beside the open request"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "itemID: id, layout: layout, onMoveOn: moveOn", "the open request knows whether the box to decide has a column of its own"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "private func moveOn(to next: String?) { open.select(next, among: store.items) }", "a decision that is kept opens the next request, in one column and in a wide layout alike"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) }))", "the stack is derived from the one open request, so a change of width carries it over"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "open.select(id, among: store.items) openItemID = nil", "a link opens the request in the one state, and is taken"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "open.keep(among: store.items, isReadEnded: store.hasReadEnded)", "what is open is let go of when it leaves the inbox"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "Button { selection.wrappedValue = item.id } label: { card }", "a card of the list beside the open request opens that request"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if layout.hasBoxColumn, let item = store.item(itemID) { columns(item) }", "the widest layout has the box to decide in a column of its own"),
        ("AgencyKit/Sources/AgencyUI/Evaluation/EvaluationScreen.swift", "notice: store.missingOrgNotice,", "the evaluation says that an org it was asked for is not the account's"),
        ("AgencyKit/Sources/AgencyUI/Evaluation/EvaluationContent.swift", "if let notice { Text(notice)", "and draws what it says"),
        ("Shared/Shell/ShellScreen.swift", "onOpenDesk: { model.router.tab = .desk }", "the requests are the desk"),
        ("App/Native/HomeShell.swift", "Ja.Device.label(isPad: UIDevice.current.userInterfaceIdiom == .pad)", "an iPad is listed as an iPad"),
    ]

    /// Lines that must not come back: a task keyed by the route it clears is cancelled by the clearing.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Results/ResultsScreen.swift", ".task(id: orgToOpen)", "the route is cleared inside the task, which changes its id and cancels the read half-way"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsScreen.swift", "@State private var path", "the open row is one value (`open`); a stack of its own would disagree with the list beside it after a change of width"),
        ("Shared/Shell/ShellScreen.swift", "DevicesScreen(", "the devices are a row of the settings, not a tab"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AttributedString(markdown", "an explanation is never read as Markdown"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "LocalizedStringKey", "an explanation is plain text, never a localized string that reads Markdown"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Link(", "nothing in an explanation is a link"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "openURL", "nothing in an explanation opens anything"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "dataDetector", "no data detection or autolinking of a URL, a number, an address or a date"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Button", "nothing in an explanation is a control"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "ProgressView", "nothing is said of a decision being signed or sent, and nothing is covered"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "SendingTray", "the tray of what is being sent is gone: a decision is a row of what was decided"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "@State private var path", "the open request is one value (`open`); a stack of its own would disagree with the list beside it after a change of width"),
    ]

    static func found(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that connects the chart's focus is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("no line that cancels the evaluation's read comes back, and the scan sees one")
    func forbiddenAbsent() throws {
        var files: [String: String] = [:]
        for path in Set(Self.forbidden.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.found(in: files).isEmpty, Comment(rawValue: Self.found(in: files).joined(separator: "\n")))
        let results = Self.forbidden[0].file
        #expect(Self.found(in: [results: TicketsScreenGuardTests.code(".task(id: orgToOpen) { orgToOpen = nil }")]).count == 1)
        #expect(Self.found(in: [results: TicketsScreenGuardTests.code("// .task(id: orgToOpen)")]).isEmpty, "a comment is not the line")
    }

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["Shared/Shell/ShellScreen.swift"] = complete["Shared/Shell/ShellScreen.swift"]?.replacingOccurrences(of: "onOpenOrgResults: { model.router.openResults(of: $0) }", with: "")
        #expect(Self.missing(in: without).count == 1)
        var commented = complete
        commented["AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift"] = TicketsScreenGuardTests.code("// onGo: { store.go(to: $0) }")
        #expect(Self.missing(in: commented).count >= 1)
    }
}
