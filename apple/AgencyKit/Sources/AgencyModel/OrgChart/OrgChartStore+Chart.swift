import AgencyAPI
import Foundation

/// The chart of people and agents in units: asked of a node that lists `orgChart`, drawn from what it answers when the org is written in units.
extension OrgChartStore {
    /// What is known of one org's chart.
    public enum ChartState: Equatable, Sendable {
        /// Asked, and not answered yet.
        case loading
        case ready(OrgChartAnswer)
        /// There is no chart to draw: the node does not serve it, or the org is not written in units. The page says the home node is too old.
        case unavailable
        case failed(String)
    }

    /// The chart of an org that has been read is written in units, so that the tree of units has something to draw: what a link to the tree (組織で見る) is offered on.
    public var hasUnits: Bool {
        orgs.contains { org in
            if case .ready? = chartStates[org.id] { return true }
            return false
        }
    }

    /// What is known of the chart of one org; `nil` for an org not asked yet.
    public func chartState(of org: String) -> ChartState? { chartStates[org] }

    /// Asks for the chart of an org that has not been read yet, as the page of units does for the org it draws, so that it says loading before the refresh has reached it. An org already
    /// asked for, or that the account does not have, is left as it is.
    public func askForChartIfNeeded(of org: String) {
        guard orgs.contains(where: { $0.id == org }) else { return }
        guard chartStates[org] == nil else { return }
        chartStates[org] = .loading
        chartTask = Task { await readChart(of: org) }
    }

    /// The chart of one org once it is read; `nil` while it is asked for, for a node or an org without it, and for a read that failed before any answer.
    public func chart(of org: String) -> OrgChartAnswer? {
        guard case .ready(let chart)? = chartStates[org] else { return nil }
        return chart
    }

    /// Waits for the read that `askForChartIfNeeded` started, for a test.
    public func chartSettled() async { await chartTask?.value }

    /// The chart of every org of the account, read at each refresh: the tree is on offer when any org is written in units.
    func readCharts() async {
        for org in orgs { await readChart(of: org.id) }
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
