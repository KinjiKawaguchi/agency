#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The head of the list of agents: the search and the choice of teams as icon buttons, the chosen teams and the words typed as chips that come off, and what is counted as an icon
/// and a number (the agents, and the conversations that wait for a reply). The numbers are left out while a team could not be read. The words typed live in this screen's state
/// only: they are never counted, logged or kept.
struct TalkListHead: View {
    let agents: [TalkableAgent]
    let shown: [TalkableAgent]
    /// The replies not read in the whole list (`TalkList.totalUnread`): drawn only when there are some.
    let unread: Int?
    @Binding var filter: TalkListFilter
    let showsCounts: Bool
    /// Whether the node searches the messages as well: the field says so, and takes no more than the node does.
    var isNodeSearch = false
    @State private var isSearching = false
    @FocusState private var isSearchFocused: Bool
    @State private var isChoosing = false

    private var choices: [TalkList.TeamChoice] { TalkList.teamChoices(agents) }
    private var chosen: [TalkList.TeamChoice] { choices.filter { filter.teams.contains($0.key) } }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 0) {
                IconButton(name: .search) {
                    isSearching.toggle()
                    // One tap opens the field with the keyboard; a second closes it.
                    isSearchFocused = isSearching
                }
                    .foregroundStyle(filter.typedWords == nil ? Color.primary : Color.accentColor)
                    .accessibilityAddTraits(isSearching ? .isSelected : [])
                IconButton(name: .filter) { isChoosing.toggle() }
                    .foregroundStyle(chosen.isEmpty ? Color.primary : Color.accentColor)
                    .accessibilityAddTraits(isChoosing ? .isSelected : [])
                if showsCounts { counts }
                Spacer(minLength: 0)
            }
            if isSearching { searchField }
            if isChoosing { teamChoices }
            applied
        }
    }

    private var counts: some View {
        let counted = TalkList.counts(shown)
        return HStack(spacing: 12) {
            count(.agent, counted.agents, Ja.Talk.Head.agents(counted.agents))
            if let unread, unread > 0 { count(.chat, unread, Ja.Inbox.newReplies(unread), hasDot: true) }
            count(.clock, counted.waiting, Ja.Talk.Head.waiting(counted.waiting))
        }
        .padding(.leading, 8)
    }

    private func count(_ icon: IconName, _ number: Int, _ word: String, hasDot: Bool = false) -> some View {
        HStack(spacing: 4) {
            // The dot only marks that something is new; the word says what, so it is hidden from a screen reader.
            Icon(icon, size: 16).overlay(alignment: .bottomTrailing) {
                if hasDot { Circle().fill(Color.primary).frame(width: 6, height: 6).offset(x: 2, y: 2).accessibilityHidden(true) }
            }
            Text(JaFormat.integer(number)).font(.subheadline.monospacedDigit())
        }
        .foregroundStyle(.secondary)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(word)
    }

    private var searchField: some View {
        TextField(isNodeSearch ? Ja.Talk.Head.searchHintNode : Ja.Talk.Head.searchHint, text: $filter.query)
            .focused($isSearchFocused)
            .autocorrectionDisabled()
            .submitLabel(.search)
            .onSubmit { isSearchFocused = false }
            .onChange(of: filter.query) { _, typed in
                if isNodeSearch, typed.count > TalkSearch.mostCharacters { filter.query = String(typed.prefix(TalkSearch.mostCharacters)) }
            }
            .roundField(focused: $isSearchFocused, minHeight: 44)
            .accessibilityLabel(Ja.Icon.word(.search))
    }

    private var teamChoices: some View {
        FlowLine(spacing: 8) {
            ForEach(choices) { choice in
                Button(choice.label) { toggle(choice.key) }
                    .buttonStyle(ChoiceStyle(isSelected: filter.teams.contains(choice.key)))
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.Talk.Head.teams)
    }

    /// The choices show what is chosen while they are open; the chips stand for it once they are closed. Words typed are a chip as well, so that a narrowed list says why.
    @ViewBuilder
    private var applied: some View {
        let words = isSearching ? nil : filter.typedWords
        let teams = isChoosing ? [] : chosen
        if words != nil || !teams.isEmpty {
            FlowLine(spacing: 8) {
                if let words { chip(Ja.Talk.Head.query(words), removing: Ja.Talk.Head.removeQuery(words)) { filter.query = "" } }
                ForEach(teams) { team in chip(team.label, removing: Ja.Talk.Head.removeTeam(team.label)) { toggle(team.key) } }
            }
        }
    }

    private func chip(_ text: String, removing word: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 4) {
                Text(text).font(.subheadline).lineLimit(1)
                Icon(.close, size: 12)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: 32)
            .overlay(Theme.controlCorner.stroke(Theme.hairline, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(word)
        .help(word)
    }

    private func toggle(_ key: String) {
        if filter.teams.contains(key) { filter.teams.remove(key) } else { filter.teams.insert(key) }
    }
}
#endif
