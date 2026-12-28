import { useSuspenseQuery } from '@tanstack/react-query'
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
import { SubscriptionCard } from '../../subscription/SubscriptionCard'
import { IconButton } from '@/icons/IconButton'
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

function Sources({ node, data, now }: { node: Extract<NodeFundingEntry, { state: 'read' }>; data: BudgetFunding; now: number }) {
  const { t } = useI18n()
  const sources = node.sources.filter(source => source.kind === 'subscription')
  if (sources.length === 0) return <p className="budget-quiet">{t.unitBudget.noSubscriptions}</p>
  return <>{sources.map(source => <SubscriptionCard key={source.id} source={source} now={now}
    windows={source.windows.filter(one => one.name === 'sevenDay')} threshold={node.isHome ? thresholdOf(data, node, source.id) : undefined}
    same={sameAsOf(data, source)} isOtherNode={!node.isHome} />)}</>
}
