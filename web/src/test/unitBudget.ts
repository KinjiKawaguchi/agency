import type { BudgetStatus, ChartUnit, OrgChart } from '../api/clientApi'
import type { BudgetFunding } from '../pages/org-chart/ui/tabs/budget/fundingAnswers'

const unit = (id: string, label: string, parent?: string, node?: string): ChartUnit => ({
  id, label, holds: { people: 1, agents: 2 }, ...(parent === undefined ? {} : { parent }), ...(node === undefined ? {} : { team: { node } }),
})
export const budgetChart: OrgChart = {
  org: 'acme', label: 'Sample org', version: 1, shape: 2, members: [],
  units: [unit('design', 'デザイン', undefined, 'https://home.example.test'), unit('product', 'プロダクトの設計と改善', 'design', 'https://home.example.test'),
    unit('research', '調査', 'design'), unit('lab', '海外の調査', 'research', 'https://lab.example.test'), unit('elsewhere', '別の部署', undefined, 'https://home.example.test')],
}
export const teamBudget = (spentUsd: number, partial = false, weekStart = '2026-11-30'): BudgetStatus => ({
  weekStart, team: { spentUsd, capUsd: 100, state: 'ok', ...(partial ? { partial: true } : {}) }, org: { spentUsd: 999, capUsd: 1000, state: 'warning' },
})
export const budgetFunding: BudgetFunding = {
  funding: { nodes: [
    { node: { origin: 'https://home.example.test', label: 'このノード' }, isHome: true, state: 'read', sources: [
      { id: 'plan', label: '制作チームの契約', kind: 'subscription', sameAs: [], windows: [{ name: 'sevenDay', lengthHours: 168, utilization: 86, resetsAt: '2026-12-07T00:00:00Z' }] },
    ] },
    { node: { origin: 'https://lab.example.test', label: '調査ノード' }, isHome: false, state: 'read', sources: [
      { id: 'plan', label: '調査チームの契約', kind: 'subscription', sameAs: [], windows: [{ name: 'sevenDay', lengthHours: 168, utilization: 91, resetsAt: '2026-12-06T00:00:00Z' }] },
    ] },
  ] },
  thresholds: [{ source: 'plan', sevenDayThreshold: 80 }],
}

/** `budgetFunding`, where the two nodes' plans report the same subscription, and the home plan also names a source of
 * a node whose subscriptions were not read. The other node lists an API key before its plan, which is no card. */
export const sameFunding: BudgetFunding = {
  ...budgetFunding,
  funding: { nodes: budgetFunding.funding.nodes.map(node => node.state !== 'read' ? node : {
    ...node,
    sources: [
      ...(node.isHome ? [] : [{ id: 'key', label: '調査チームのAPIキー', kind: 'apiKey' as const, sameAs: [], windows: [] }]),
      ...node.sources.map(source => ({
        ...source,
        sameAs: node.isHome
          ? [{ origin: 'https://lab.example.test', source: 'plan' }, { origin: 'https://far.example.test', source: 'max' }]
          : [{ origin: 'https://home.example.test', source: 'plan' }],
      })),
    ],
  }) },
}
