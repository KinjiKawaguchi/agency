#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What a drawer holds: the request's thread, or the comments on the page.
enum PageDrawerTab: Identifiable, CaseIterable {
    case thread
    case comments

    var id: Self { self }
}

/// A request with a page, laid out as the agreed page-first mock: the page fills the main pane under one header bar of two icon buttons, the drawer of the thread and the comments on the page,
/// and Decide with the check, which opens a menu that holds the box to decide as it is everywhere. In the widest layout the drawer stands at the right of the page; elsewhere it is a sheet.
/// What the box signs, and how, is the box's: this view only places it.
struct PageRequestScreen<Menu: View, Thread: View, Comments: View, Composer: View>: View {
    let title: String
    let author: String
    let page: Explanation.Page
    /// The request asks a question: the button is Reply, not Decide.
    let isQuestion: Bool
    let layout: InboxLayout
    let threadCount: Int
    let commentCount: Int
    /// The explanation is not the one the owner was shown: the notice says so above the page, and what sends waits.
    let isHeld: Bool
    let onReadExplanation: () -> Void
    @Binding var isMenuOpen: Bool
    @ViewBuilder let menu: () -> Menu
    @ViewBuilder let thread: () -> Thread
    @ViewBuilder let comments: () -> Comments
    /// The box to comment, at the foot of either tab.
    @ViewBuilder let composer: () -> Composer

    @State private var isDrawerOpen = false
    @State private var tab: PageDrawerTab = .thread

    /// In the widest layout the drawer takes a column of the pane.
    private var hasDrawerColumn: Bool { layout.hasBoxColumn }

    var body: some View {
        HStack(spacing: 0) {
            VStack(spacing: 0) {
                header
                Divider()
                if isHeld { ExplanationChangedNotice(onRead: onReadExplanation).padding(Theme.gutter) }
                PageBlock(author: author, page: page, isFilling: true)
            }
            if hasDrawerColumn, isDrawerOpen {
                Divider()
                drawer.frame(width: InboxLayout.boxWidth)
            }
        }
        .sheet(isPresented: sheetIsOpen) { drawer.presentationDetents([.large]).roundSheet() }
    }

    /// The drawer is a sheet wherever it has no column of its own.
    private var sheetIsOpen: Binding<Bool> {
        Binding(get: { isDrawerOpen && !hasDrawerColumn }, set: { isDrawerOpen = $0 })
    }

    // MARK: The header: two icon buttons

    private var header: some View {
        HStack(spacing: 4) {
            AuthoredText(text: title).font(.headline).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            toggleButton(.chat, word: Ja.InboxItem.openDrawer(messages: threadCount, comments: commentCount), isOn: isDrawerOpen) { isDrawerOpen.toggle() }
            toggleButton(.check, word: isQuestion ? Ja.InboxItem.reply : Ja.InboxItem.decide, isOn: isMenuOpen) { isMenuOpen.toggle() }
                .popover(isPresented: $isMenuOpen) { menuContent }
        }
        .padding(.horizontal, Theme.gutter)
        .frame(minHeight: 44)
    }

    /// An icon button that is lit while what it opens is open.
    private func toggleButton(_ name: IconName, word: String, isOn: Bool, action: @escaping () -> Void) -> some View {
        IconButton(name: name, word: word, action: action)
            .foregroundStyle(isOn ? Color.accentColor : Color.primary)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    /// The menu of Decide: the box to decide, in a popover that is a sheet on a phone.
    private var menuContent: some View {
        VStack(spacing: 0) {
            HStack {
                Spacer(minLength: 0)
                IconButton(name: .close, word: nil) { isMenuOpen = false }
            }
            .padding(.horizontal, Theme.gutter)
            ScrollView { menu().padding(Theme.gutter) }
        }
        .frame(minWidth: 320, idealWidth: InboxLayout.boxWidth, minHeight: 320)
        .presentationCompactAdaptation(.sheet)
    }

    // MARK: The drawer: the thread and the comments on the page

    private var drawer: some View {
        VStack(spacing: 0) {
            HStack(spacing: 16) {
                ForEach(PageDrawerTab.allCases) { one in tabButton(one) }
                Spacer(minLength: 0)
                IconButton(name: .close, word: nil) { isDrawerOpen = false }
            }
            .padding(.horizontal, Theme.gutter).frame(minHeight: 44)
            Divider()
            ScrollView {
                Group {
                    if tab == .thread { thread() } else { comments() }
                }
                .padding(Theme.gutter)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            composer()
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.InboxItem.drawer)
    }

    private func tabButton(_ one: PageDrawerTab) -> some View {
        let isSelected = one == tab
        return Button { tab = one } label: {
            Text(one == .thread ? Ja.InboxItem.thread(threadCount) : Ja.InboxItem.pageComments(commentCount))
                .font(.subheadline.weight(isSelected ? .bold : .regular))
                .padding(.vertical, 10)
                .overlay(alignment: .bottom) { if isSelected { Rectangle().frame(height: 2) } }
        }
        .buttonStyle(.plain)
        .foregroundStyle(isSelected ? Color.accentColor : Color.secondary)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
#endif
