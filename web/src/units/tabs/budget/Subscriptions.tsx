import { useSuspenseQuery } from '@tanstack/react-query'
import type { FundingCard } from '../../../../../bindings/FundingCard'
import type { NodeFundingEntry } from '../../../../../bindings/NodeFundingEntry'
import type { ChartUnit } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { aboutQuery, POLL_MS } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { fundingFor } from './funding'
import { thresholdOf } from './budgetModel'
import '../../../i18n/areas/unitBudget'

export function Subscriptions({ org, teams }: { org: string; teams: readonly ChartUnit[] }) {
  const { t } = useI18n()
  return <section className="budget-section"><h3>{t.unitBudget.subscriptions}</h3>
    <Region what={t.unitBudget.subscriptions} skeleton={<Loading quiet><Skeleton kind="line" /><Skeleton kind="short" /></Loading>}>
      <FundingAccess org={org} teams={teams} />
    </Region>
  </section>
}

function FundingAccess(props: { org: string; teams: readonly ChartUnit[] }) {
  const api = useApi()
  const { t } = useI18n()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  return about.capabilities.includes('orgProgress') ? <FundingRead {...props} /> : <p>{t.unitBudget.unsupported}</p>
}

const originOf = (value: string): string => { try { return new URL(value).origin } catch { return value } }

function FundingRead({ org, teams }: { org: string; teams: readonly ChartUnit[] }) {
  const api = useApi()
  const { t } = useI18n()
  const { data, refetch } = useSuspenseQuery({ queryKey: ['unit-budget-funding', org], queryFn: () => fundingFor(api, org), staleTime: POLL_MS, refetchInterval: POLL_MS })
  const origins = new Set(teams.flatMap(one => one.team === undefined ? [] : [originOf(one.team.node)]))
  const nodes = data.funding.nodes.filter(one => origins.has(originOf(one.node.origin)))
  if (nodes.length === 0) return <p>{t.unitBudget.unavailable}</p>
  return <>{nodes.map(node => <div key={node.node.origin} className="budget-funding-node">
    <h4>{node.node.label}</h4><p className="muted">{node.isHome ? t.unitBudget.subscriptionsHint : t.unitBudget.otherNodes}</p>
    {node.state === 'read' ? (node.sources.filter(source => source.kind === 'subscription').length === 0 ? <p>{t.unitBudget.noSubscriptions}</p> :
      node.sources.filter(source => source.kind === 'subscription').map(source => <Subscription key={source.id} source={source} threshold={thresholdOf(data, node, source.id)} />)) : <FundingUnavailable node={node} retry={() => void refetch()} />}
  </div>)}</>
}

function FundingUnavailable({ node, retry }: { node: Exclude<NodeFundingEntry, { state: 'read' }>; retry: () => void }) {
  const { t } = useI18n()
  const text = node.state === 'notShown' ? t.unitBudget.notShown : node.state === 'notOffered' ? t.unitBudget.notOffered : t.unitBudget.unavailable
  return <div className="budget-notice"><p>{text}</p>{node.state === 'unreachable' ? <button className="btn small" onClick={retry}>{t.loading.tryAgain}</button> : null}</div>
}

function Subscription({ source, threshold }: { source: FundingCard; threshold: number | undefined }) {
  const { t, fmt } = useI18n()
  const window = source.windows.find(one => one.name === 'sevenDay')
  const used = window === undefined ? undefined : fmt.percent(window.utilization)
  return <article className="budget-subscription"><h4>{source.label}</h4>
    {window === undefined || used === undefined ? <p>{t.unitBudget.noUsage}</p> : <>
      <p className="budget-usage">{t.unitBudget.usedBefore}<strong>{used}</strong>{t.unitBudget.usedAfter}</p>
      <Gauge label={threshold === undefined ? t.unitBudget.usageLabel(used) : t.unitBudget.thresholdLabel(used, fmt.percent(threshold))}
        value={window.utilization} end={100} startLabel="0%" endLabel={t.unitBudget.allowance}
        {...(threshold === undefined ? {} : { limit: { at: threshold, label: t.unitBudget.threshold(fmt.percent(threshold)), caution: true } })} />
      <div className={threshold !== undefined && window.utilization > threshold ? 'budget-notice' : 'muted'}>
        {threshold !== undefined && window.utilization > threshold ? <strong>{t.unitBudget.overThreshold}</strong> : null}
        <p>{t.unitBudget.reset(fmt.dateTime(window.resetsAt))}</p>
      </div>
    </>}
  </article>
}
