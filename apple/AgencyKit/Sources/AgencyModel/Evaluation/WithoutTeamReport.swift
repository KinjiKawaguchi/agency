import AgencyAPI
import Foundation

/// The org's pull requests without a team as the evaluation draws them (`docs/glossary.md`): merged in a repository that teams share, with no
/// option in the board's team field on the issue they close, or closing none. The node counts each once; this only words what it said, by
/// repository and then the total, as the web does.
public struct WithoutTeamReport: Equatable, Sendable {
    public struct Row: Equatable, Sendable, Identifiable {
        public let repo: String
        public let merged: String
        /// Each type that has any, with how many: `新機能 1 · 修正 2`.
        public let byType: String
        public let reverts: String
        public var id: String { repo }
    }

    public let rows: [Row]
    public let total: Row

    public init(_ part: OrgWithoutTeam) {
        rows = part.byRepository.map { Self.row($0.repo, merged: $0.merged, reverts: $0.reverts) }
        total = Self.row(Ja.Evaluation.WithoutTeam.total, merged: part.merged, reverts: part.reverts)
    }

    private static func row(_ repo: String, merged: MergedCounts, reverts: Int) -> Row {
        Row(repo: repo, merged: JaFormat.integer(merged.total), byType: byType(merged), reverts: JaFormat.integer(reverts))
    }

    /// The types a count has, in the screen's order, with how many of each.
    static func byType(_ counts: MergedCounts) -> String {
        MergedCounts.Kind.allCases.filter { counts[$0] > 0 }.map { "\(Ja.Evaluation.kind($0)) \(counts[$0])" }.joined(separator: " · ")
    }

    /// What a team that lists pull requests without a team says under its numbers: how many merged in its repositories with no team,
    /// reverts included. `nil` when it lists none.
    static func note(_ repositories: [WithoutTeamRepository]?) -> String? {
        let count = WireNumber.sum((repositories ?? []).map { WireNumber.adding($0.merged.total, $0.reverts) })
        return count == 0 ? nil : Ja.Evaluation.WithoutTeam.inTeam(count)
    }
}
