import { useSuspenseQuery } from '@tanstack/react-query'
import { useState } from 'react'
import type { NodeFundingEntry } from '../../../../../../../bindings/NodeFundingEntry'
import type { ChartUnit } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { aboutQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Nothing, Part } from '@/shared/Part'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { fundingQuery } from './funding'
import { useFundingAccess } from './useFundingAccess'
import { sameAsOf, thresholdOf } from './budgetModel'
import type { BudgetFunding } from './fundingAnswers'
import { SubscriptionCard } from '@/funding/SubscriptionCard'
import { reachesAt } from '@/funding/forecast'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/unitBudget'

export function Subscriptions({ org, teams }: { org: string; teams: readonly ChartUnit[] }) {
  const { t } = useI18n()
  return <Region what={t.unitBudget.subscriptions} skeleton={<Part title={t.unitBudget.subscriptions} icon="clock"><Loading quiet><Skeleton kind="line" /><Skeleton kind="short" /></Loading></Part>}>
      <FundingAccess org={org} teams={teams} />
    </Region>
}

function FundingAccess(props: { org: string; teams: readonly ChartUnit[] }) {
  const api = useApi()
  const { t } = useI18n()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  const access = useFundingAccess(about.capabilities.includes('orgProgress'))
  if (access === 'none' || access === 'loading') return null
  return about.capabilities.includes('orgProgress') ? <FundingRead {...props} /> : <Nothing icon="clock">{t.unitBudget.unsupported}</Nothing>
}

const originOf = (value: string): string => { try { return new URL(value).origin } catch { return value } }

function FundingRead({ org, teams }: { org: string; teams: readonly ChartUnit[] }) {
  const api = useApi()
  const { t } = useI18n()
  const { data: access, refetch } = useSuspenseQuery(fundingQuery(api, org))
  if (access.status === 'none') return null
  const data = access.data
  const origins = new Set(teams.flatMap(one => one.team === undefined ? [] : [originOf(one.team.node)]))
  const nodes = data.funding.nodes.filter(one => origins.has(originOf(one.node.origin)))
  if (nodes.length === 0) return <Nothing icon="clock">{t.unitBudget.unavailable}</Nothing>
  const now = Date.now()
  return <Part title={t.unitBudget.subscriptions} icon="clock">
    {nodes.map(node => <FundingNode key={node.node.origin} node={node} data={data} now={now} retry={() => void refetch()} />)}
  </Part>
}

/** One node and what its funding says: the home node's sources with the line to watch, another node's usage and reset only, or why there is none. */
function FundingNode({ node, data, now, retry }: { node: NodeFundingEntry; data: BudgetFunding; now: number; retry: () => void }) {
  const { t } = useI18n()
  const words = t.unitBudget
  const status = node.isHome ? words.home : node.state === 'read' ? words.readableLess : node.state === 'unreachable' ? words.unreadable : node.state === 'notShown' ? words.notShared : words.notSupported
  return <div className="budget-funding-node">
    <div className="budget-node-head"><strong>{node.isHome ? words.thisNode : node.node.label}</strong><small>{status}</small></div>
    {node.state === 'read' ? <Sources node={node} data={data} now={now} /> : node.state === 'unreachable' ? <div className="budget-notice budget-failed" role="status"><span>{words.couldNotRead}</span><IconButton icon="refresh" onClick={retry} /></div>
      : <p className="budget-quiet"><span className="budget-ring" aria-hidden="true" />{node.state === 'notShown' ? words.notShown : words.cannotShare(node.release)}</p>}
  </div>
}

const SHOWN_PLANS = 5
type Plan = Extract<NodeFundingEntry, { state: 'read' }>['sources'][number]

/** A current warning stays in view even when it is on a later plan. */
function needsAttention(source: Plan, now: number, threshold: number | undefined): boolean {
  return source.windows.some((one) => {
    if (Date.parse(one.resetsAt) <= now) return false
    if (one.utilization >= 100 || one.forecast?.fullAt !== undefined || one.forecast?.status === 'willRunOut') return true
    return one.name === 'sevenDay' && threshold !== undefined && (one.utilization > threshold || reachesAt(one, threshold, now) !== undefined)
  })
}

function Sources({ node, data, now }: { node: Extract<NodeFundingEntry, { state: 'read' }>; data: BudgetFunding; now: number }) {
  const { t, fmt } = useI18n()
  const [isWhole, setWhole] = useState(false)
  const sources = node.sources.filter(source => source.kind === 'subscription')
  if (sources.length === 0) return <p className="budget-quiet">{t.unitBudget.noSubscriptions}</p>
  const plans = sources.map((source) => {
    const threshold = node.isHome ? thresholdOf(data, node, source.id) : undefined
    return { source, threshold, needsAttention: needsAttention(source, now, threshold) }
  })
  const shown = plans.filter((one, index) => index < SHOWN_PLANS || one.needsAttention)
  const rest = plans.slice(SHOWN_PLANS).filter((one) => !one.needsAttention)
  const draw = ({ source, threshold }: (typeof plans)[number]) => (
    <SubscriptionCard key={source.id} source={source} now={now} threshold={threshold}
      windows={source.windows.toSorted((left, right) => right.lengthHours - left.lengthHours)}
      same={sameAsOf(data, source)} isOtherNode={!node.isHome} />
  )
  return <>
    {shown.map(draw)}
    {rest.length === 0 ? null : <>
      {isWhole ? rest.map(draw) : null}
      <PlainButton look="ghost" aria-expanded={isWhole} onClick={() => setWhole(!isWhole)}>
        {isWhole ? t.unitBudget.foldPlans : t.unitBudget.morePlans(fmt.integer(rest.length))}
      </PlainButton>
    </>}
  </>
}
