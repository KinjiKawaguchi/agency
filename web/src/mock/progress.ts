// Made-up numbers for the mock node's `GET /api/orgs/{org}/progress`: the evaluation's numbers added up by day and by team as the node does, the members' time with the
// owner's view, and the funding of the node's own sources and of other nodes in each of the states the node gives. Every name is fictional.
import type { OrgProgress } from '../../../bindings/OrgProgress'
import { evaluationReport } from './evaluation.ts'
import { fundingSources } from './fixtures.ts'

const TYPES = ['feat', 'fix', 'refactor', 'docs', 'test', 'chore', 'other'] as const
const emptyCounts = () => ({ feat: 0, fix: 0, refactor: 0, docs: 0, test: 0, chore: 0, other: 0 })
const added = (a: ReturnType<typeof emptyCounts>, b: ReturnType<typeof emptyCounts>) => Object.fromEntries(TYPES.map((type) => [type, a[type] + b[type]])) as ReturnType<typeof emptyCounts>
const cents = (value: number): number => Math.round(value * 100) / 100

/** The funding the mock node shows: its own sources (the second reported by another node as the same account), another node it reads, and one in each state it cannot be read. */
export function fundingOf(now: Date): OrgProgress['funding'] {
  const own = fundingSources(now).filter((source) => source.kind === 'subscription').map(({ id, label, kind, windows, readAt }) => ({ id, label, kind, windows, ...(readAt === undefined ? {} : { readAt }), sameAs: id === 'lab' ? [{ origin: 'https://lab-server.example', source: 'lab' }] : [] }))
  const home = { node: { origin: 'https://node.example.com', label: 'alice' }, isHome: true, state: 'read' as const, sources: own }
  const lab = own.find((source) => source.id === 'lab')
  return {
    nodes: [
      home,
      { node: { origin: 'https://lab-server.example', label: 'lab-server' }, isHome: false, state: 'read', sources: lab === undefined ? [] : [{ ...lab, sameAs: [{ origin: 'https://node.example.com', source: 'lab' }] }] },
      { node: { origin: 'https://office-mac.example', label: 'office-mac' }, isHome: false, state: 'unreachable', reason: 'The node did not answer.' },
      { node: { origin: 'https://partner.example', label: 'partner' }, isHome: false, state: 'notShown' },
      { node: { origin: 'https://old-laptop.example', label: 'old-laptop' }, isHome: false, state: 'notOffered', release: 'v0.6.0' },
    ],
  }
}

export function progressReport(org: string, teams: readonly string[], days: number, now: Date, unavailable: string | undefined): OrgProgress {
  const left = unavailable
  const shown = teams.filter((team) => team !== left)
  const evaluation = evaluationReport(org, shown, days, now, true)
  const byDay = new Map<string, { merged: ReturnType<typeof emptyCounts>; reverts: number; costUsd: number }>()
  for (const team of evaluation.teams) {
    for (const day of team.byDay) {
      const one = byDay.get(day.date) ?? { merged: emptyCounts(), reverts: 0, costUsd: 0 }
      byDay.set(day.date, { merged: added(one.merged, day.merged), reverts: one.reverts + day.reverts, costUsd: one.costUsd + day.costUsd })
    }
  }
  const members = evaluation.teams.flatMap((team) => (team.participants ?? []).map((one) => ({ team: team.team, name: one.name, busySeconds: one.busySeconds, waitingSeconds: one.waitingSeconds, idleSeconds: one.idleSeconds, costUsd: one.costUsd, merged: one.merged })))
  const busy = members.reduce((sum, one) => sum + one.busySeconds, 0)
  const idle = members.reduce((sum, one) => sum + one.idleSeconds, 0)
  const merged = evaluation.teams.reduce((sum, team) => added(sum, team.summary.merged), emptyCounts())
  const reverts = evaluation.teams.reduce((sum, team) => sum + team.summary.reverts, 0)
  const costUsd = cents(evaluation.teams.reduce((sum, team) => sum + team.byDay.reduce((total, day) => total + day.costUsd, 0), 0))
  const count = TYPES.reduce((sum, type) => sum + merged[type], 0) + reverts
  const home = fundingOf(now).nodes.find((node) => node.isHome)
  return {
    org,
    days,
    from: evaluation.from,
    until: evaluation.until,
    generatedAt: now.toISOString(),
    merged,
    reverts,
    byDay: [...byDay.entries()].toSorted(([a], [b]) => a.localeCompare(b)).map(([date, one]) => ({ date, merged: one.merged, reverts: one.reverts, costUsd: cents(one.costUsd) })),
    byTeam: evaluation.teams.map((team) => ({ team: team.team, merged: team.summary.merged, reverts: team.summary.reverts, costUsd: cents(team.byDay.reduce((sum, day) => sum + day.costUsd, 0)) })),
    members,
    membersBusy: members.filter((one) => one.busySeconds > 0).length,
    costUsd,
    ratios: { ...(busy + idle === 0 ? {} : { utilization: Math.round((busy / (busy + idle)) * 1000) / 1000 }), ...(count === 0 ? {} : { costPerMergedPrUsd: cents(costUsd / count) }) },
    funding: fundingOf(now),
    thresholds: (home?.state === 'read' ? home.sources : []).map((source) => ({ source: source.id, sevenDayThreshold: 80 })),
    unavailable: left === undefined || !teams.includes(left) ? [] : [{ team: left, reason: 'Its node did not answer.' }],
    weekStart: new Date(now.getTime() - ((now.getUTCDay() + 6) % 7) * 86_400_000).toISOString().slice(0, 10),
    budget: { capUsd: 600, spentUsd: 412, state: 'ok' },
  }
}
