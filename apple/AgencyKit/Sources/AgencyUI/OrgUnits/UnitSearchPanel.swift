#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The tree's search: a field over the tree, and while words are in it the matches (each with the units above it) in place of the tree. Choosing one clears the words and hands the match
/// to the page, which opens it in the tree.
struct UnitSearchPanel<Tree: View>: View {
    let chart: OrgChartAnswer
    let tree: UnitTree
    let onOpen: (UnitSearchHit) -> Void
    @ViewBuilder let content: Tree
    @State private var query = ""

    private var hits: [UnitSearchHit] { UnitSearch.hits(for: query, in: chart, tree: tree) }
    private var isSearching: Bool { !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            field
            if isSearching { results } else { content }
        }
    }

    private var field: some View {
        TextField(Ja.OrgUnits.Search.placeholder, text: $query)
            .textFieldStyle(.plain)
            .padding(.horizontal, 14)
            .frame(minHeight: Theme.minTarget)
            .background(Theme.card, in: Theme.controlCorner)
            .overlay(Theme.controlCorner.stroke(Theme.hairline))
            .padding(.horizontal, Theme.gutter)
    }

    @ViewBuilder
    private var results: some View {
        let found = hits
        if found.isEmpty {
            Text(Ja.OrgUnits.Search.none).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(.horizontal, Theme.gutter)
        } else {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(found) { hit in row(hit) }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.OrgUnits.Search.resultsLabel)
            }
        }
    }

    private func row(_ hit: UnitSearchHit) -> some View {
        Button {
            query = ""
            onOpen(hit)
        } label: {
            HStack(spacing: 8) {
                icon(of: hit)
                VStack(alignment: .leading, spacing: 2) {
                    Text(hit.label).font(.subheadline.weight(.semibold)).lineLimit(2).multilineTextAlignment(.leading)
                    if !hit.path.isEmpty {
                        Text(hit.path.joined(separator: Ja.OrgUnits.Search.pathSeparator)).font(.caption).foregroundStyle(.secondary).lineLimit(2).multilineTextAlignment(.leading)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Theme.gutter)
            .frame(minHeight: Theme.minTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .overlay(alignment: .top) { Theme.hairline.frame(height: 1) }
    }

    @ViewBuilder
    private func icon(of hit: UnitSearchHit) -> some View {
        switch hit.memberKind {
        case .agent: Icon(.agent).accessibilityLabel(Ja.Icon.word(.agent))
        case .person: Icon(.person).accessibilityLabel(Ja.Icon.word(.person))
        // A unit, and a member of a kind this app does not know, have no icon: the unknown is not taken for a person.
        case .unknown, nil: Color.clear.frame(width: 20, height: 20)
        }
    }
}

/// A hairline at each level above a row, under the fold of the unit that holds it, so that the parent of a row in a deep tree is told by a line and not only by the step.
struct UnitGuides: View {
    let depth: Int

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<depth, id: \.self) { _ in
                Theme.hairline.frame(width: 1).frame(width: UnitTreeView.indent, alignment: .leading)
            }
        }
        .padding(.leading, Theme.rowInset + UnitTreeView.foldWidth / 2)
        .accessibilityHidden(true)
    }
}
#endif
