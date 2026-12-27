#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// Under an org's tree: which version of the org's definition each of its nodes holds against the newest, as the web draws it (`web/src/pages/org-chart/ui/convergence/OrgConvergence.tsx`). Nothing is
/// drawn for an org the node does not show it for (not the owner, no capability, a refusal). Until the node answers the lines are bars, never a version.
struct ConvergenceSection: View {
    let store: ConvergenceStore
    let org: String
    /// The clock the times are said against.
    var now: () -> Date = Date.init

    var body: some View {
        let body = store.body(of: org)
        if body != .hidden {
            VStack(alignment: .leading, spacing: 6) {
                Theme.hairline.frame(height: 1)
                Text(Ja.Convergence.title).font(.subheadline.weight(.bold)).padding(.top, 4).accessibilityAddTraits(.isHeader)
                content(of: body)
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, 12)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Ja.Convergence.title)
        }
    }

    @ViewBuilder
    private func content(of body: ConvergenceBody) -> some View {
        switch body {
        case .hidden:
            EmptyView()
        case .loading:
            ConvergenceSkeleton()
        case .failed(let why):
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.Loading.couldNotLoad(Ja.Convergence.what, why: why)).font(.subheadline).wrapping()
                Button(Ja.Loading.tryAgain) { Task { await store.reload(org: org) } }.buttonStyle(.bordered).font(.subheadline)
            }
            .notice(Theme.danger)
        case .answer(let answer):
            let lines = ConvergenceRows.lines(of: answer, now: now())
            Text(lines.newest).font(.footnote).foregroundStyle(.secondary).wrapping().accessibilityIdentifier("convergence-newest")
            ForEach(lines.nodes) { ConvergenceNodeView(node: $0) }
        }
    }
}

/// The lines while the node is asked: bars of the shape of the answer, no version standing in for one that has not come.
private struct ConvergenceSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach([160, 220, 200], id: \.self) { width in
                Capsule().fill(Theme.card).frame(width: CGFloat(width), height: 12).redacted(reason: .placeholder)
            }
        }
        .padding(.top, 4)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Convergence.loading)
    }
}

/// One node: its label (the home node marked as this node) and origin, then what it holds or why that is not known. A late node is drawn in red, with what it holds.
private struct ConvergenceNodeView: View {
    let node: ConvergenceNodeLines

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Rectangle().fill(node.isLate ? Theme.danger : Theme.hairline).frame(width: Theme.ruleWidth - 1)
            VStack(alignment: .leading, spacing: 2) {
                (Text(node.label).fontWeight(.bold) + Text(node.isHome ? " (\(Ja.Convergence.thisNode))" : "") + Text("  ") + Text(node.origin).font(.caption).foregroundStyle(.secondary))
                    .font(.subheadline).wrapping()
                if let version = node.version {
                    Text([version, node.tookAt].compactMap { $0 }.joined(separator: " · ")).font(.footnote)
                        .foregroundStyle(node.isLate ? Theme.danger : Color.primary).wrapping()
                }
                if let late = node.late { Text(late).font(.footnote.weight(.semibold)).foregroundStyle(Theme.danger).wrapping() }
                if let body = node.body { Text(body).font(.footnote).foregroundStyle(.secondary).wrapping() }
                ForEach(node.teams) { team in
                    (Text(team.team).font(.system(.caption, design: .monospaced)) + Text(" ") + Text(team.state)).font(.footnote).foregroundStyle(.secondary).wrapping()
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(node.isLate ? "convergence-late" : "convergence-node")
    }
}
#endif
