import AgencyAPI
import Foundation

/// What the section of the tasks a member holds says (`web/src/pages/org-chart/ui/person/HeldTasks.tsx`). The tickets are the owner's alone, so a viewer the node does not give them to has no section,
/// and a read that fails is the section's failure; a member no team names is not counted as holding none.
public enum HeldSection: Equatable, Sendable {
    /// No section: not for this viewer, or a member who is in no team and that no team names.
    case hidden
    /// The words stay and the number and the list are bars: the owner's access, or the teams, or the tickets are still being read.
    case awaited
    /// No team names them: the sentence says whether that is known, or that some team could not be read and may.
    case unnamed(isAgent: Bool, unread: [String])
    /// The tickets could not be read.
    case failed(String)
    case known(HeldTasks, unread: [String])

    /// - Parameters:
    ///   - answer: the owner's tickets of the org, as last read; `failure` is why the last read failed when it did.
    public static func of(
        _ page: MemberPage, chart: OrgChartAnswer, names: MemberNames, access: TabAccess, answer: OrgTicketsAnswer?, failure: String?
    ) -> HeldSection {
        let member = page.member
        guard member.kind == .agent || member.team != nil || page.hasReading, access != .none else { return .hidden }
        guard access != .loading, case .known(let named, let unreadViews) = names else { return .awaited }
        if named.isEmpty { return .unnamed(isAgent: member.kind == .agent, unread: unreadViews) }
        guard let answer else { return failure.map(HeldSection.failed) ?? .awaited }
        let held = HeldTasks.of(answer, names: named)
        // A team the tickets lack and a team whose view could not be read are both ones whose tasks of the member are not known; each is named once.
        let lacking = held.unread.map { id in chart.units.first { $0.id == id }?.label ?? id }
        var seen = Set<String>()
        return .known(held, unread: (lacking + unreadViews).filter { seen.insert($0).inserted })
    }
}
