import Foundation
import Testing

/// The desk is the requests the owner decides and the way a decision is made: the pile and its filters, a request open with its explanation, the box that sends the decision and the confirmation before it, and the sign-in that runs again when the node asks for it. The rules are tested in `AgencyModel`; the lines that connect them to a screen are in SwiftUI and app files that no test here compiles. A line that is missing leaves a
/// screen that does not do what its rules say, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The app wires the desk, the inbox and the sign-in")
struct DeskWiringGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    /// Lines that have to be in the source, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", ".disabled(!controls.canDecide) .sendsWithCommandReturn(controls.returnSends == .decide && DeskKeys.bindsSendKey(isBehindSheet: isBehindSheet), label: controls.decideLabel)", "Command-Return presses the main button when the words are no comment, and only when it could be pressed"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", ".disabled(!controls.canComment) .sendsWithCommandReturn(controls.returnSends == .comment && DeskKeys.bindsSendKey(isBehindSheet: isBehindSheet), label: Ja.InboxItem.comment)", "Command-Return sends the comment, the words with no option picked, and only when it could be sent"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if isSent { keyboardShortcut(.return, modifiers: .command).help(Ja.InboxItem.withSendKey(label)) } else { self }", "the key is Command-Return, so a plain Return is a line feed and the Return that confirms a Japanese conversion, and the button's help names it"),
        ("Shared/Shell/ShellScreen.swift", "scope: Bindable(model.router).deskScope,", "the desk is given the team it is asked to show"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "DeskScopeLine(scope: store.scope(scope), onShowAll: { scope = nil })", "the desk says that it shows one team, or that the account has none such, and has the way back to every team"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "items: store.scopedItems(scope), signatures: store.scopedSignatures(scope),", "the pile and the changes to sign are the team's when the desk is asked for one"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "situation: store.scopedSituation(scope), now: Date()", "the sentence over the pile counts the team's, when the desk is asked for one"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if skipsNext { store.confirmation.set(isRequired: false) }", "the checkbox of the confirmation turns it off"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".sheet(item: $sheet) { sheetContent($0) }", "the confirmation and the box are sheets"),
        ("Shared/Native/NativeSession.swift", "signInAgain: SignInAgain(renew: { await renewal.run() }, renewedTokenRefused: { token in await renewal.renewedTokenRefused(token) })", "the desk's client runs the Access sign-in again when the node says to, and sends the request once more"),
        ("Shared/Access/SignInRenewal.swift", "if tokens.current()?.value == token { tokens.clear() }", "a token the node refused after a sign-in made it is forgotten: nothing opens the sign-in again by itself"),
        ("Shared/Access/SignInRenewal.swift", "if outcome != .signedIn { tokens.clear() }", "a sign-in that makes no token forgets the token the node refused, so that it is not sent again"),
        ("Shared/Access/SignInRenewal.swift", "if let running { return await running.value }", "the requests that wait for the sign-in share one, not one for each read"),
        ("Shared/Native/NativeSession.swift", "confirmation: DecisionConfirmation(storage: DecisionConfirmationDefaults())", "the desk keeps the choice on this device"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { return } if store.confirmation.isRequired || watch?.isConfirmationForced == true {", "nothing is signed on an explanation the owner has not been shown"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if store.confirmation.isRequired || watch?.isConfirmationForced == true { watch?.confirmationShown()", "the first decision after a replaced explanation is confirmed whatever the setting says"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".onChange(of: isHeld) { _, held in if held { sheet = nil } }", "a replaced explanation closes every sheet, the confirmation too"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { return } let pile = store.items", "nothing is signed on an unread explanation, whichever way the signing was reached"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "showsExplanation: store.listsRichRequests", "the explanation is drawn only for a node that lists richRequests"),
        ("Shared/Native/NativeSession.swift", "desk.nodeSaid(nodeAbout)", "what the node says of itself decides whether the explanations it serves are drawn"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onReadExplanation: { watch?.acknowledge(now: store.explanation(of: item)) }", "the owner can say they have read a replaced explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".task(id: \"\\(itemID)|\\(store.listsRichRequests)|\\(store.item(itemID) != nil)\") { guard let item = store.item(itemID) else { return } watch = ExplanationWatch(seeing: store.explanation(of: item)) }", "the explanation shown at the opening is the one decisions are made on, whichever way the request is laid out, with the drawer closed too"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "skipsNext = false if case .box = sheet { confirmationOverBox = PendingConfirmation(reply: reply) } else { sheet = .confirm(reply) } } else { Task { await send(reply) } }", "a decision is confirmed first when the owner has not turned the confirmation off, and sent at once when they have"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "Task { await send(reply) } }, onCancel: onCancel", "the confirmation sends what it showed, and can be given up"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "guard !isHeld else { sheet = nil; confirmationOverBox = nil; return } if skipsNext { store.confirmation.set(isRequired: false) }", "the confirmation does not send while the explanation is held, whatever the sheet says"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if case .box = sheet { confirmationOverBox = PendingConfirmation(reply: reply) } else { sheet = .confirm(reply) }", "a decision made from the box in its sheet is confirmed over it"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".sheet(item: $confirmationOverBox) { pending in confirmSheet(pending.reply) { confirmationOverBox = nil } }", "cancelling that confirmation shows the box the owner came from"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "sheet = nil confirmationOverBox = nil Task { await send(reply) }", "signing closes the box and the confirmation over it"),
        ("AgencyKit/Sources/AgencyUI/Desk/ConfirmSheet.swift", "ScrollView { details.padding(Theme.gutter) } buttons.padding(.horizontal, Theme.gutter)", "the confirmation's words scroll and its two buttons stay under them"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "isDeviceChecked: isDeviceChecked, isStatic: isStatic, isHeld: isExplanationChanged,", "the box that sends waits while the explanation is replaced"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if isExplanationChanged { ExplanationChangedNotice(onRead: onReadExplanation) }", "a replaced explanation is said above the box"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "} else if !post.text.isEmpty { AuthoredText(text: post.text).font(.body).wrapping() }", "the first post draws the text of the request when it has no explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "Text(Ja.InboxItem.blocked(item.blockedPeople.count))", "a request says how many members cannot go on until it is decided"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if showsExplanation, let explanation = request.explanation { ExplanationView(explanation: explanation, author: post.who, columns: layout.isSplit ? 2 : 1) } else if !post.text.isEmpty {", "the first explanation is what the author wrote in parts when the node served it, and context otherwise"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "layout: layout, showsAnswer: showsAnswer,", "the open request knows the layout, so that the parts of an explanation stand two to a row when it is wide"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "decided: store.decidedRows", "what the owner decided is a row of the inbox at once, kept on this device or listed by the node"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "onSendAgain: { id in Task { await store.outbox.sendAgain(id) } }, onDiscard: { id in store.discardDecision(id) }", "a decision that did not get through can be sent again and discarded"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "DecidedRowsView(rows: DecidedRows.visible(shownRecent, isFolded: isFolded(.recent)), failure: recentFailure, now: now, isSignInEnded: isSignInEnded, onSendAgain: onSendAgain, onDiscard: onDiscard, onOpen: onOpenDecided, words: query.words)", "the rows of what was decided are drawn with their buttons, and press to open the decision"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canSendAgain { Button(Ja.InboxItem.resend) { onSendAgain(row.id) }", "a row that did not get through has the button that sends it again"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "row.details(at: now, pause: pause)", "a row says what the model gives it: that the node refused the decision, when a try waits and says nothing of a button it has not got, what discarding does (tied to the web's words in `DecidedRowsTests`)"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if canDiscard { Button(Ja.InboxItem.discard, role: .destructive) { onDiscard(row.id) }", "a row refused for good has the button that discards it"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "private var shownRecent: [DecidedRow] { DecidedRows.shown(decided, filter: filter, query: query) }", "the rows left follow the rule of the model, which never hides a decision that did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if !isFolded(.recent) || shownRecent.contains(where: \\.isFailed) {", "a folded group is still drawn when a decision in it did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "rows: DecidedRows.visible(shownRecent, isFolded: isFolded(.recent))", "a folded group still draws what did not get through"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "list.presentation(decidedCount: shownRecent.count, hasFailedDecision: shownRecent.contains(where: \\.isFailed), hasDecidedFailure: recentFailure != nil)", "what is drawn below the groups follows the rule of the model"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", ".disabled(query.isSearching)", "a heading cannot be tapped while every group is open for a search"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", ".onChange(of: store.shownThread.map(\\.id)) { previous, current in light(ThreadArrival.ids(from: previous, to: current)) }", "the entries that came are the ones after the old last, and are lit"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "guard !reducesMotion, !ids.isEmpty else { return }", "nothing is lit under Reduce Motion"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "withAnimation(.easeOut(duration: 1.4)) { arrived.subtract(ids) }", "the light fades out"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", ".transition(.opacity) .id(entry.id)", "a new entry comes in by opacity"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "if let waiting = store.waitingLine { WaitingLine(text: waiting).transition(.opacity) }", "the waiting line has the dot and fades in"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "case .glide: withAnimation(Motion.spring) { proxy.scrollTo(last, anchor: .bottom) }", "the thread follows a new entry with the spring"),
        ("AgencyKit/Sources/AgencyUI/Talk/WaitingLine.swift", ".animation(reducesMotion ? nil : .easeInOut(duration: 0.9).repeatForever(autoreverses: true), value: isDim)", "the dot pulses, and stands still under Reduce Motion"),
        ("AgencyKit/Sources/AgencyUI/Talk/WaitingLine.swift", ".onAppear { isDim = !reducesMotion }", "the dot starts to pulse only when motion is wanted"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".moves(with: [store.sendFailure, store.textProblem?.composerWords])", "a failure of a send comes and goes with motion"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift", ".moves(with: voice.state) .moves(with: voice.interim.isEmpty)", "the voice lines come and go with motion"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if presentation.showsDecided { recentSection }", "the decisions made lately are drawn when the rule says so"),
        ("AgencyKit/Sources/AgencyUI/FoldChevron.swift", ".rotationEffect(.degrees(isOpen ? 90 : 0)) .animation(Motion.scroll(reducesMotion: reducesMotion), value: isOpen)", "one chevron turns, with the spring and at once under Reduce Motion"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTreeRows.swift", "FoldChevron(isOpen: isOpen).foregroundStyle(.secondary).frame(width: UnitTreeView.foldWidth, height: Theme.minTarget)", "the fold of a unit is the turning chevron"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskRows.swift", "FoldChevron(isOpen: isOpen).foregroundStyle(.secondary).frame(width: 16)", "the fold of a task group is the turning chevron"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTreeView.swift", ".animation(Motion.scroll(reducesMotion: reducesMotion), value: shift) .moves(with: rows.map(\\.id))", "the tree slides with the spring and not under Reduce Motion, and the rows a fold shows or hides come and go with it"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTreeView.swift", ".transition(.opacity) .id(row.id)", "a row of the tree comes and goes by opacity"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "if presentation.isNothing { nothing(list) }", "nothing shown says so"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onJumpToFirst: { withAnimation(Motion.scroll(reducesMotion: reducesMotion)) { proxy?.scrollTo(RequestDetail.firstPostID, anchor: .top) } }", "a long exchange has a way to its first explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if !isThreadOnly { heading } posts", "the box to decide is above the posts, so that nothing has to be scrolled past to answer"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "preference(key: DecideBoxBottomKey.self, value: box.frame(in: .named(Self.scrollSpace)).maxY) }) } }", "the screen knows where the box to decide ends"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if showsExplanation, !isThreadOnly, let page = request.explanation?.page { pageBlock(page, author: post.who) }", "the thread in the drawer draws no second page: the page is the main pane"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if let item = store.item(itemID), let page = pageToShow(in: item) { pageScreen(item, page: page) }", "a request with a page has the page as its main pane"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "store.listsRichRequests ? item.request.explanation?.page : nil", "a page is drawn only for a node that lists richRequests, as the explanation is"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onDecide: { isPageMenuOpen = false; decide(item) }, onComment: { isPageMenuOpen = false; comment() },", "the menu of Decide closes before the confirmation is shown, since one sheet shows at a time"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".onChange(of: isHeld) { _, held in if held { isPageMenuOpen = false; sheet = nil } }", "a replaced explanation closes the menu and the confirmation over a page too"),
        ("AgencyKit/Sources/AgencyUI/Motion.swift", "static let spring = Animation.spring(duration: 0.35, bounce: 0)", "the app's spring does not bounce"),
        ("AgencyKit/Sources/AgencyUI/Motion.swift", "static func animation(reducesMotion: Bool) -> Animation { reducesMotion ? fade : spring }", "under Reduce Motion a change only fades"),
        ("AgencyKit/Sources/AgencyUI/Motion.swift", "static func scroll(reducesMotion: Bool) -> Animation? { reducesMotion ? nil : spring }", "under Reduce Motion a scroll the app makes is not animated"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", ".moves(with: Shape(rows: list.sections.map { $0.items.map(\\.id) }, folds: controller.folds))", "a row that leaves or arrives and a group that folds move with the spring"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "} } .transition(.opacity) } }", "a row comes and goes by opacity"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", ".moves(with: controller.isFilterOpen)", "the filter panel opens with the spring"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", ".moves(with: isExpanded)", "older posts expand with the spring"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", ".moves(with: showsDocument)", "the document opens with the spring"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "detail(layout).animation(Motion.fade, value: open.itemID)", "the request beside the list is swapped by a cross-fade"),
        ("AgencyKit/Sources/AgencyUI/UnderlineTabs.swift", "withAnimation(Motion.scroll(reducesMotion: reducesMotion)) { proxy.scrollTo(shown, anchor: .center) }", "the tab scroll is not animated under Reduce Motion"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "withAnimation(Motion.scroll(reducesMotion: reducesMotion)) { proxy?.scrollTo(RequestDetail.firstPostID, anchor: .top) }", "the jump to the first explanation is not animated under Reduce Motion"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "thread: { detail(item, showsAnswer: false, isThreadOnly: true, proxy: nil) },", "the drawer's thread has neither the box nor the page"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onPlace: { store.setPlace($0, for: itemID) }, choosesFirst: true", "the menu of Decide over a page shows the options first, and the comment and the button once one is chosen"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageCommentComposer.swift", ".sendsWithCommandReturn(true, label: Ja.InboxItem.comment)", "the drawer's comment is sent from the keyboard as the decide box's is"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if PageCommentComposer.isAvailable(for: item) {", "commenting without deciding is in the drawer of the thread"),
        ("AgencyKit/Sources/AgencyUI/Haptics.swift", "sensoryFeedback(trigger: trigger) { old, new in moment(old, new)?.system }", "the haptics go through one place, which asks HapticMoment"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "content.haptic(trigger: draft.optionKey) { HapticMoment.picked(from: $0, to: $1) }", "picking an option is felt"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".haptic(trigger: failure) { HapticMoment.failureAppeared(from: $0, to: $1) }", "a send that failed is felt once, whichever box says it"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "decisionsKept += 1", "a kept decision is counted on the screen that outlives the request"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", ".haptic(trigger: decisionsKept) { _, _ in .success }", "a kept decision is felt"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", ".haptic(trigger: pairing?.status) { HapticMoment.phoneAdded(from: $0, to: $1) }", "this phone being added is felt on the desk"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".haptic(trigger: store.sendFailure) { HapticMoment.failureAppeared(from: $0, to: $1) }", "a message that could not be sent is felt"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift", ".haptic(trigger: voice.isListening) { HapticMoment.listening(from: $0, to: $1) }", "the microphone starting and stopping is felt"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/PriorityControl.swift", ".haptic(trigger: store.keptPriorityLine(of: task, in: org, now: Date()) != nil) { HapticMoment.becameTrue(from: $0, to: $1) }", "a priority the node kept is felt"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/PriorityControl.swift", ".haptic(trigger: store.priorityFailure(of: task)) { HapticMoment.failureAppeared(from: $0, to: $1) }", "a priority the node refused is felt"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/EnterNumberSheet.swift", ".haptic(trigger: message) { _, new in switch new { case .saved: .success case .problem: .error case nil: nil } }", "what the node said of a number is felt"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitBudgetChangeControls.swift", "changesTaken += 1", "a budget change that the node took is counted on the control, which outlives its sheet"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitBudgetChangeControls.swift", ".haptic(trigger: changesTaken) { _, _ in .success }", "a budget change that the node took is felt"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitBudgetChangeControls.swift", ".haptic(trigger: change.failure(org: org, unit: unit)) { HapticMoment.failureAppeared(from: $0, to: $1) }", "a budget change that the node refused is felt"),
        ("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift", ".haptic(trigger: pairing) { HapticMoment.phoneAdded(from: $0, to: $1) }", "this phone being added is felt on the devices screen"),
        ("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift", ".haptic(trigger: removal?.removing) { old, new in removal.flatMap { HapticMoment.ending(from: old, to: new, failures: $0.failures) } }", "a removal that ends is felt on the card, which outlives the row"),
        ("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift", ".haptic(trigger: rename?.renaming) { old, new in rename.flatMap { HapticMoment.ending(from: old, to: new, failures: $0.failures) } }", "a rename that ends is felt"),
        ("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift", ".haptic(trigger: confirming) { HapticMoment.ending(from: $0, to: $1, failures: confirmFailures) }", "a device that was being added and no longer is is felt"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "private var showsWriting: Bool { controls.showsWriting(choosesFirst: choosesFirst) }", "the comment and the button to decide wait for a choice when the options come first"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if controls.showsComment && !choosesFirst { commentButton }", "the menu of Decide has no button to comment without deciding"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if let pageRecommends, !choosesFirst {", "the page's recommendation is the mark on its option only, with no long note over the options"),
        ("AgencyKit/Sources/AgencyUI/Mock/MockFrame.swift", "if let notice = Ja.Mock.notice(for: state) { Text(notice).font(.footnote).foregroundStyle(.secondary).wrapping() }", "a mock that is being made ready or could not be drawn says so under its frame"),
        ("AgencyKit/Sources/AgencyUI/Mock/MockFrame.swift", ".animation(.easeInOut(duration: 0.25), value: state.isPage)", "the page takes the place of the words by cross-fading"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageRequestScreen.swift", "PageBlock(author: author, page: page, isFilling: true)", "the page fills the main pane"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageRequestScreen.swift", "if isHeld { ExplanationChangedNotice(onRead: onReadExplanation).padding(Theme.gutter) }", "a replaced explanation is said above the page"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageRequestScreen.swift", ".presentationCompactAdaptation(.sheet)", "the menu of Decide is a sheet on a phone, where a popover would not fit"),
        ("Shared/Shell/ShellChrome.swift", ".task(id: BannerWatch(banners: model.session?.news.banners, isVoiceOverOn: isVoiceOverOn)) { if !isVoiceOverOn { await model.dismissBannersSoon() } }", "the banners stay while VoiceOver is on"),
        ("AgencyKit/Sources/AgencyUI/News/NewsBannerStack.swift", ".transition(reducesMotion ? .opacity : .move(edge: .top).combined(with: .opacity))", "under Reduce Motion the banners only fade"),
        ("AgencyKit/Sources/AgencyUI/News/NewsBannerStack.swift", ".animation(settle, value: banners)", "the banners come and go with their own spring, not the shell's default"),
        ("AgencyKit/Sources/AgencyUI/News/NewsBannerStack.swift", "if NewsBannerSwipe.dismisses(projectedEnd: value.predictedEndTranslation.height) { onClose() } withAnimation(settle) { drag = 0 }", "a drag upward closes the banners when its projected end is far enough, and otherwise they settle back"),
        ("AgencyKit/Sources/AgencyUI/News/NewsBannerStack.swift", ".frame(minWidth: Theme.minTarget, minHeight: Theme.minTarget) .contentShape(Rectangle())", "the cross has a touch area of 44 points"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", ".id(Self.firstPostID)", "the first explanation can be scrolled to"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".onPreferenceChange(DecideBoxBottomKey.self) { boxBottom = $0 }", "the screen knows where the box to decide is"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", ".foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget) } }", "the button that takes every condition off has a touch area of 44 points"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", ".foregroundStyle(Color.accentColor) .frame(minHeight: Theme.minTarget) .contentShape(Rectangle())", "a chip of a condition has a touch area of 44 points, drawn 36 high"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", ".overlay(Theme.controlCorner.stroke(isOn ? Color.accentColor : Theme.hairline)) .frame(minHeight: Theme.minTarget) .contentShape(Rectangle())", "a chip of the filter has a touch area of 44 points, drawn 36 high"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "WrappingRow(spacing: 6, lineSpacing: 0) {", "the chips keep their drawn gap between lines, with touch areas that do not overlap"),
        ("AgencyKit/Sources/AgencyUI/Inbox/WrappingRow.swift", "y += rowHeight + (lineSpacing ?? spacing);", "a layout can be given the gap between its lines"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", ".frame(minHeight: Theme.minTarget, alignment: .bottom) .contentShape(Rectangle())", "the heading of a group that folds has a touch area of 44 points"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "DecideBar.isShown(item: item, boxBottom: boxBottom)", "the bar is shown while the box is out of sight"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "DecideBarView(bar: DecideBar(item: item, draft: store.draft(for: itemID)), failure: failure, isHeld: isHeld) { sheet = .box }", "the bar opens the box in a sheet"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if case .failed(let reason) = status { return reason }", "the bar is given why the last send failed, since the box that says it can be out of sight"),
        ("Widgets/DeskWidget.swift", ".widgetURL(WidgetContent.link)", "a tap on a widget leads to the inbox, the list its count is of"),
        ("App/AgencyApp.swift", "if WidgetLink.opensInbox(url) { appDelegate.push.open(NotificationTap(link: .inbox, node: nil)) }", "the app opens the inbox from the widget's link"),
        ("AgencyKit/Sources/AgencyWidget/WidgetViews.swift", "Text(WidgetWording.displayName).font(.caption2).lineLimit(1) } }", "the small text of a widget is Dynamic Type's caption, not a fixed size"),
        ("AgencyKit/Sources/AgencyWidget/WidgetViews.swift", "if let staleNote { Text(staleNote).font(.caption2).foregroundStyle(.secondary).lineLimit(1) }", "the note that a widget is out of date is as large as the smallest text of the system"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBarView.swift", "if let failure { Text(Ja.Paper.sendFailed(failure))", "a failed send is said on the bar, above its buttons"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBarView.swift", "ViewThatFits(in: .horizontal) { HStack(spacing: 8) { mainButton(lineLimit: 1); commentButton } VStack(spacing: 8) { mainButton(lineLimit: nil); commentButton } }", "the bar's buttons stand one above the other, the main one first and its whole label shown, when they do not fit side by side"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBarView.swift", "Text(bar.mainLabel).font(.headline).lineLimit(lineLimit).multilineTextAlignment(.center) .fixedSize(horizontal: false, vertical: true)", "the main label wraps to the lines it needs and is not cut"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "onOpenDecided: { id in open.select(DecidedKey.key(of: id), among: store.items) }", "a recent decision of the node's log opens by its own key, beside the requests"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if let decisionID = DecidedKey.decisionID(in: id) { DecidedRequestScreen(store: store, decisionID: decisionID) }", "in one column an opened decision is read in its own screen"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "DecidedRequestScreen(store: store, decisionID: decisionID, layout: layout)", "beside the list an opened decision is read in its own screen"),
        ("AgencyKit/Sources/AgencyUI/Inbox/DecidedRowsView.swift", "if let onOpen, !row.isKept { Button { onOpen(row.id) } label: { summary(row) }.buttonStyle(.plain) }", "a row the node lists opens, and one kept on this device does not"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecidedRequestScreen.swift", "layout: layout, showsAnswer: false, onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}", "the decision is read with no box to decide and nothing that sends"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecidedRequestScreen.swift", "reading = await store.readDecision(id: decisionID)", "the decision is read from the node when it is opened"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if let voice, !isStatic { VoiceMicButton(voice: voice).disabled(!controls.canPick) }", "the note has the mic of talk, and it is off where the options are"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if let voice, !isStatic { VoiceControls(voice: voice) }", "what the voice says while it listens is shown under the note"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".environment(\\.noteVoice, voice)", "the voice of the open request reaches the box wherever it is drawn"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "voice?.stopForSending()", "what is heard after the press that sends is not in what is signed"),
        ("AgencyKit/Sources/AgencyUI/Desk/NoteVoice.swift", "write: { [weak store] words, separator in store?.appendDictated(words, separator: separator, to: itemID) }", "the voice writes the note of its request and nothing else"),
        ("AgencyKit/Sources/AgencyUI/Desk/NoteVoice.swift", "canListen: { [weak store] in store?.canDictate(into: itemID) == true }", "the voice listens only for a request whose note can be written"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "itemID: id, voice: voice, onMoveOn: { moveOn(to: $0, in: layout) }", "one column opens the request with the voice"),
        ("Shared/Shell/ShellScreen.swift", "voice: voiceKit, onSignInAgain: signInAgain", "the app gives the desk the voice of talk and its settings row"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageBlock.swift", "PageBlockRun(author: author, page: page, isFilling: isFilling).id(PageKey(page))", "a block of a page is made again when the page is replaced, so a host never draws the old page beside the new explanation"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageBlock.swift", "minHeight: isFilling ? Self.fillingFloor : 420", "a page that fills its pane keeps a height, so one squeezed to nothing is not left running unseen"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageBlock.swift", "static let fillingFloor: CGFloat = 120", "the floor is 120 points"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "ToolbarItem(placement: .cancellationAction) { Button(Ja.InboxItem.close) { sheet = nil } }", "the sheet can be closed, where a way to give up goes"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".sheet(item: $sheet) { sheetContent($0) }", "the one sheet holds the box to decide or the confirmation"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "sheet = nil onMoveOn(Desk.next(after: itemID, in: pile))", "the sheet closes when the decision is kept, and the next request opens"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", ".presentationDetents([.large])", "the sheet of the box is as tall as it can be, so that the box is in reach with the keyboard up"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "IconButton(name: .filter) { isFilterOpen.toggle() }", "the filter is an icon that opens the choices"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", ".foregroundStyle(query.chosenCount > 0 ? Color.primary : Color.secondary)", "the filter icon is darker while a place or a drafter narrows the list"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "IconButton(name: .search, action: toggleSearch)", "the search is an icon that opens the field"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "Button { query.drop(condition) } label:", "a chip takes its condition off"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxFilters.swift", "Icon(.close, size: 14)", "a chip closes with the set's close icon, not a typed cross"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "InboxFilterBand(query: $controller.query,", "the pile draws the band"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if pairing.isJustAdded { addedNotice(pairing) }", "the inbox says once that the phone that waited was added"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", ".onChange(of: open.itemID) { _, id in if id != nil { withAnimation { pairing?.noteAddedSeen() } } }", "opening a request lets the words go"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "Text(Ja.Pairing.added).font(.subheadline).wrapping().notice(Theme.good)", "the words are a notice with the good colour's rule"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "private func moveOn(to next: String?, in layout: InboxLayout) { decisionsKept += 1 open.select(InboxSelection.opens(afterDeciding: next, in: layout), among: store.items) }", "a decision that is kept opens the next request, in one column and in a wide layout alike"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "Text(store.isFirstSignIn ? Ja.Desk.notSignedInYet : Ja.Desk.signInEnded)", "a sign-in that was never made says so, and does not say that it ended"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if store.isFirstSignIn { Button(Ja.Desk.signIn, action: onSignInAgain).buttonStyle(.borderedProminent) } else { Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent) }", "and its button asks to sign in, not to sign in again"),
        ("AgencyKit/Sources/AgencyUI/Desk/PairingCard.swift", "if case .atTheNode(let command) = approval { Text(command).font(.subheadline.monospaced()).textSelection(.enabled).wrapping() }", "the command to run at the node is set apart in monospace and can be selected and copied on its own"),
        ("AgencyKit/Sources/AgencyUI/Desk/InboxNoticeLine.swift", ".padding(.horizontal, Theme.gutter).padding(.vertical, 8) .frame(maxWidth: .infinity, alignment: .leading) .background(.bar)", "the notice line stands on the bar material across the width, so that the cards that scroll under it do not draw through its words"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxSkeleton.swift", "if holdsFilterBand { InboxFilterBand(query: .constant(InboxQuery()), line: \"\", isFilterOpen: .constant(false), isEnabled: false) }", "the loading inbox holds the place of the band, so that the cards do not move down when the answer comes"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecidedRequestScreen.swift", "InboxSkeleton(holdsFilterBand: false)", "a decided request that is being read has no band to hold the place of"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "Ago.text(from: InboxCardWords.lastMoved(item).date, now: now)", "a card says when its request last moved"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "InboxCardWords.line(of: item)", "a card says who drafted it and who waits"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", ".accessibilityValue(unreadReplies > 0 ? Ja.Inbox.newReplyMark : \"\")", "a screen reader is told of a new reply, as the dot tells the eye"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift", "if let line = InboxCardWords.answerLine(of: item) {", "a card says whom the viewer answers for, when it is a seat or an outside party"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "private var isRead: Bool { store.hasAnswer && store.scope(scope) != .reading }", "a desk asked for one team draws its loading state, not another team's requests, until that team is known"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if isRead { pile(part: .all) } else if isLoading { InboxSkeleton() }", "one column draws the inbox, or its loading state"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact)", "the layout follows the width the desk has and its size class, not the device"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "if layout.isSplit { split(layout) } else { phone }", "a wide window has the list beside the open request"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "itemID: id, layout: layout, voice: voice, onMoveOn: { moveOn(to: $0, in: layout) }", "the open request knows whether the box to decide has a column of its own"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) }))", "the stack is derived from the one open request, so a change of width carries it over"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "open.select(id, among: store.items) openItemID = nil", "a link opens the request in the one state, and is taken"),
        ("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift", "open.keep(among: store.items, isReadEnded: store.hasReadEnded)", "what is open is let go of when it leaves the inbox"),
        ("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift", "Button { selection.wrappedValue = item.id } label: { card }", "a card of the list beside the open request opens that request"),
        ("AgencyKit/Sources/AgencyUI/Desk/ConfirmSheet.swift", "Text(Ja.InboxItem.confirmHint(protection))", "the confirmation before a decision names how this device confirms, so that a key that takes the passcode never says Face ID alone"),
        ("AgencyKit/Sources/AgencyUI/Desk/ConfirmSheet.swift", "@Environment(\\.keyProtection) private var protection", "the confirmation reads the protection of this device's key, as the box to decide does"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "if layout.hasBoxColumn, let item = store.item(itemID) { columns(item) }", "the widest layout has the box to decide in a column of its own"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetailScreen.swift", "onPick: { store.toggleOption($0, for: itemID) },", "pressing the picked option again lets go of it, wherever the box is drawn"),
        ("AgencyKit/Sources/AgencyUI/Desk/OptionCard.swift", ".accessibilityAddTraits(isPicked ? [.isToggle, .isSelected] : .isToggle)", "VoiceOver says an option is a toggle that is picked or not"),
    ]

    /// Lines that must not come back, each with why.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyWidget/WidgetViews.swift", ".font(.system(size: 9))", "no text of a widget is below the 11 points of the system's smallest text"),
        ("AgencyKit/Sources/AgencyWidget/WidgetViews.swift", "minimumScaleFactor(0.7)", "a name that is shrunk to fit is drawn below the smallest text"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AttributedString(markdown", "an explanation is never read as Markdown"),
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

    @Test("every line that connects the desk, the inbox and the sign-in is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("no line that an explanation, a decision or a team scope must not have comes back")
    func forbiddenAbsent() throws {
        var files: [String: String] = [:]
        for path in Set(Self.forbidden.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.found(in: files).isEmpty, Comment(rawValue: Self.found(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line and a file that has a banned one, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        let first = Self.required[0]
        #expect(Self.missing(in: [first.file: ""]).contains { $0.contains(first.code) }, "a file without the line misses it")
        #expect(Self.missing(in: [first.file: TicketsScreenGuardTests.code("// " + first.code)]).contains { $0.contains(first.code) }, "a line in a comment is not the line")
        let banned = Self.forbidden[0]
        #expect(Self.found(in: [banned.file: TicketsScreenGuardTests.code(banned.code)]).count == 1)
        #expect(Self.found(in: [banned.file: TicketsScreenGuardTests.code("// " + banned.code)]).isEmpty, "a comment is not the line")
    }
}
