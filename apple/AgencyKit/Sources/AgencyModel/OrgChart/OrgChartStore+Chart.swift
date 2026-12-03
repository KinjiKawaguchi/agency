import AgencyAPI
import Foundation

/// The chart of people and agents in units: asked of a node that lists `orgChart`, drawn from what it answers when the org is written in units.
extension OrgChartStore {
    /// What is known of one org's chart.
    public enum ChartState: Equatable, Sendable {
        /// Asked, and not answered yet.
        case loading
        case ready(OrgChartAnswer)
        /// There is no chart to draw: the node does not serve it, or the org is not written in units. The org is drawn from its definition.
        case unavailable
        case failed(String)
    }

    /// The state of the chart of the one org drawn; `nil` when every org is drawn, or none.
    public var chartState: ChartState? {
        guard !isAll, let org else { return nil }
        return chartStates[org.id]
    }

    /// The chart of an org that has been read is written in units, so that the tree of units has something to draw. Any org's: the page of units chooses its own org, and does not move
    /// the one the org chart page draws, so what the page is offered on does not depend on which is chosen.
    public var hasUnits: Bool {
        orgs.contains { org in
            if case .ready? = chartStates[org.id] { return true }
            return false
        }
    }

    /// Asks for the chart of an org that has not been asked for, as the page of units does when its own choice of org is one the org chart page does not draw. An org already asked for, or
    /// that the account does not have, is left as it is.
    public func askForChartIfNeeded(of org: String) {
        guard orgs.contains(where: { $0.id == org }) else { return }
        // The org stays one this store reads at each refresh, so its chart is kept current and a read that failed is made again by "try again".
        chartsOfOtherPages.insert(org)
        guard chartStates[org] == nil else { return }
        chartStates[org] = .loading
        chartTask = Task { await readChart(of: org) }
    }

    /// The chart of one org once it is read; `nil` while it is asked for, for a node or an org without it, and for a read that failed before any answer.
    public func chart(of org: String) -> OrgChartAnswer? {
        guard case .ready(let chart)? = chartStates[org] else { return nil }
        return chart
    }

    /// The chart of people and agents is what the screen draws, whatever its state; the definition's chart is for a node without it.
    public var usesChart: Bool {
        guard let state = chartState else { return false }
        return state != .unavailable
    }

    /// The chart of the org drawn, rooted at the focus, with its units folded as they are. `nil` until the chart is read, and for a focus the org does not have.
    public var drawing: ChartDrawing? {
        guard case .ready(let chart)? = chartState, !isFocusMissing else { return nil }
        return ChartDrawing(chart, folded: folds[chart.org] ?? [], focus: focus?.id)
    }

    /// What is known of the chart of one org, in the chart of every org too: each org is drawn in its own shape, an org in units from the node's chart and the others
    /// from their definitions. `nil` for an org not asked yet.
    public func chartState(of org: String) -> ChartState? { chartStates[org] }

    /// The chart of an org written in units as the chart of every org draws it: from the top, with its units folded as they are. `nil` until it is read.
    public func drawing(of org: String) -> ChartDrawing? {
        guard case .ready(let chart)? = chartStates[org] else { return nil }
        return ChartDrawing(chart, folded: folds[org] ?? [])
    }

    /// The orgs of the chart of every org that are drawn from the node's chart and not from their definition: the ones that are in units, and the ones that are not known to
    /// be anything else yet (a definition's chart is never drawn for a frame in place of the chart that comes).
    var chartedOrgs: Set<String> {
        Set(orgs.map(\.id).filter { chartStates[$0] != .unavailable })
    }

    /// Folds a unit of the org drawn, or opens it when it is folded.
    public func toggleFold(_ unit: String) {
        guard let id = org?.id else { return }
        toggleFold(unit, in: id)
    }

    /// Folds a unit of one org's chart, or opens it when it is folded.
    public func toggleFold(_ unit: String, in org: String) {
        guard case .ready(let chart)? = chartStates[org] else { return }
        var folded = folds[chart.org] ?? []
        if !folded.insert(unit).inserted { folded.remove(unit) }
        folds[chart.org] = folded
    }

    /// Folds every unit below the root that has something in it, or opens them all. What is not drawn keeps how it was.
    public func foldAll(_ isFolded: Bool) {
        guard case .ready(let chart)? = chartState, !isFocusMissing else { return }
        foldAll(isFolded, of: chart, focus: focus?.id)
    }

    /// The same for one org's chart as the chart of every org draws it, from its top.
    public func foldAll(_ isFolded: Bool, in org: String) {
        guard case .ready(let chart)? = chartStates[org] else { return }
        foldAll(isFolded, of: chart, focus: nil)
    }

    private func foldAll(_ isFolded: Bool, of chart: OrgChartAnswer, focus: String?) {
        let drawn = Set(ChartDrawing(chart, folded: [], focus: focus).foldable)
        let before = folds[chart.org] ?? []
        folds[chart.org] = isFolded ? before.union(drawn) : before.subtracting(drawn)
    }

    /// Waits for the read that `choose` started, for a test.
    public func chartSettled() async { await chartTask?.value }

    /// The orgs whose charts are drawn: every org when all are drawn, else the one org.
    private var drawnOrgIDs: [String] { isAll ? orgs.map(\.id) : (org.map { [$0.id] } ?? []) }

    func startReadingChart() {
        let ids = drawnOrgIDs
        guard !ids.isEmpty else { return }
        // At once, so that the screen of an org not asked yet is loading and never the definition's chart for a frame.
        for id in ids where chartStates[id] == nil { chartStates[id] = .loading }
        chartTask = Task { for id in ids { await readChart(of: id) } }
    }

    /// The charts read at each refresh: the orgs the org chart page draws, and the orgs the page of units has asked for.
    func readDrawnChart() async {
        let drawn = drawnOrgIDs
        let others = orgs.map(\.id).filter { chartsOfOtherPages.contains($0) && !drawn.contains($0) }
        for id in drawn + others { await readChart(of: id) }
    }

    /// Reads the chart of one org: the capability first, then the chart. An answer that is no longer the latest read of the org is dropped; a
    /// chart that was read stays on screen when a later read fails.
    func readChart(of org: String) async {
        let read = (chartReads[org] ?? 0) + 1
        chartReads[org] = read
        if chartStates[org] == nil { chartStates[org] = .loading }
        let state = await askForChart(of: org)
        guard chartReads[org] == read, let state else { return }
        switch (state, chartStates[org]) {
        case (.failed, .ready?): break
        default: chartStates[org] = state
        }
    }

    /// `nil` when the read was cancelled and says nothing.
    private func askForChart(of org: String) async -> ChartState? {
        let (source, retry) = (self.source, self.retry)
        do {
            let about = try await knownAbout()
            guard about.has(.orgChart) else { return .unavailable }
            let chart = try await retry.run { try await source.orgChart(org: org) }
            // The chart's agents sit in units; an org not written in them keeps the definition's chart, which shows the agents of each team.
            return chart.isInUnits ? .ready(chart) : .unavailable
        } catch NodeError.http(404, _) {
            return .unavailable
        } catch where DeskStore.isCancelled(error) {
            return nil
        } catch {
            if TeamFailure(error: error).signInEnded { needsSignIn = true }
            return .failed(DeskStore.reason(error))
        }
    }

    /// What the node says of itself: asked until it has answered, then kept. A node without the route has no capabilities.
    private func knownAbout() async throws -> About {
        if let nodeAbout { return nodeAbout }
        let (source, retry) = (self.source, self.retry)
        let said: About
        do { said = try await retry.run { try await source.about() } } catch NodeError.http(404, _) { said = About(capabilities: []) }
        nodeAbout = said
        return said
    }
}
