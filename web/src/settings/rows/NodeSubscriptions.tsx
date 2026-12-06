import type { Funding, UsageWindow } from '../../api/clientApi'
import { useApi } from '../../api/context'
import { meQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { errorOf } from '../../reading/reading'
import { useRead } from '../../reading/useRead'
import { Loading, Skeleton } from '../../shared/Skeleton'
import { SubscriptionCard } from '../../funding/SubscriptionCard'
import { ReadFailed } from '../ReadFailed'
import { useReadAgain } from './ownerOffer'
import '../../i18n/areas/unitBudget'

/** Weekly first: it is the one that decides how much work fits. */
const ORDER: ReadonlyArray<UsageWindow['name']> = ['sevenDay', 'fiveHour']

const windowsOf = (source: Funding): UsageWindow[] => ORDER.flatMap((name) => source.windows.filter((one) => one.name === name))

/**
 * The subscriptions the home node runs on, as the node gives them: each one's weekly and five-hour windows with the forecast to their reset and what it means.
 * A node that gives none says so, not a count. While it is read, the heading stands with bars where the numbers go.
 */
export function NodeSubscriptions() {
  const { t } = useI18n()
  const me = useRead(meQuery(useApi()))
  const readAgain = useReadAgain(['me'])
  const now = Date.now()
  return (
    <section className="settings-subs">
      <h3 className="us-h">{t.unitBudget.subscriptions}</h3>
      {me.status === 'unreadable' ? (
        <ReadFailed error={errorOf(me.failures)} onRetry={readAgain} />
      ) : me.status !== 'complete' ? (
        <Loading quiet>
          <Skeleton kind="line" />
          <Skeleton kind="short" />
        </Loading>
      ) : me.value.funding.length === 0 ? (
        <p className="muted">{t.unitBudget.noSubscriptions}</p>
      ) : (
        me.value.funding.map((source) => <SubscriptionCard key={source.id} source={source} windows={windowsOf(source)} now={now} hasVerdict />)
      )}
    </section>
  )
}
