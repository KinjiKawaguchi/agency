// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import type { Funding, UsageWindow } from '../../api/clientApi'
import { useApi } from '../../api/context'
import { meQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { SubscriptionCard } from '../../funding/SubscriptionCard'
import '../../i18n/areas/unitBudget'

/** Weekly first: it is the one that decides how much work fits. */
const ORDER: ReadonlyArray<UsageWindow['name']> = ['sevenDay', 'fiveHour']

const windowsOf = (source: Funding): UsageWindow[] => ORDER.flatMap((name) => source.windows.filter((one) => one.name === name))

/**
 * The subscriptions the home node runs on, as the node gives them: each one's weekly and five-hour windows with the forecast to their reset and what it means. Nothing is drawn until the
 * node has said who the viewer is; a node that gives none says so, not a count.
 */
export function NodeSubscriptions() {
  const { t } = useI18n()
  const me = useQuery(meQuery(useApi()))
  if (me.data === undefined) return null
  const now = Date.now()
  return (
    <section className="settings-subs">
      <h3 className="us-h">{t.unitBudget.subscriptions}</h3>
      {me.data.funding.length === 0 ? <p className="muted">{t.unitBudget.noSubscriptions}</p> : me.data.funding.map((source) => <SubscriptionCard key={source.id} source={source} windows={windowsOf(source)} now={now} hasVerdict />)}
    </section>
  )
}
