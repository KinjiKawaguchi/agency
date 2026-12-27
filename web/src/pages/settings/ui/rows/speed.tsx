import { keepPreviousData } from '@tanstack/react-query'
import { ApiError } from '@/api/client'
import { useApi } from '@/api/context'
import { metricsQuery } from '@/api/lazyQueries/metrics'
import { useI18n } from '@/i18n'
import { inNodeReads } from '@/metrics/latency'
import { useBoundText } from '@/metrics/useBound'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Skeleton } from '@/shared/Skeleton'
import type { Offer, SettingsContext, SettingsRow } from '../../model/row'
import '@/i18n/areas/settingsScreen'

/** The tables and the charts are fetched when the row is opened: the code of the settings is the part every row shares. */
const NodeSpeedSection = lazyPage(() => import('@/metrics/NodeSpeedSection').then((section) => ({ default: section.NodeSpeedSection })))

/** The period the list's value is about: the last day, as the section's first period is. */
const PERIOD_DAYS = 1

/** The node's speeds are the owner's: a node that refuses them to the viewer (403) leaves the row out, as it leaves out the section. */
function useOffer(context: SettingsContext): Offer {
  // A member hosted by the node is not offered the node's measurements, and is not to be seen asking for them.
  const metrics = useRead({ ...metricsQuery(useApi(), PERIOD_DAYS), placeholderData: keepPreviousData, enabled: context.isMember })
  if (!context.isMember) return 'no'
  // What was read stays offered while it is read again (`keepPreviousData` keeps the answer in place).
  if (metrics.status === 'loading') return 'loading'
  if (metrics.status !== 'unreadable') return 'yes'
  const error = errorOf(metrics.failures)
  return error instanceof ApiError && error.status === 403 ? 'no' : 'yes'
}

/** The median of every read the node served in its own process over the last day, as the bucket's upper bound the node gave. */
function Value() {
  const { t } = useI18n()
  const { bound } = useBoundText()
  const metrics = useRead(metricsQuery(useApi(), PERIOD_DAYS))
  if (metrics.status === 'unreadable') return <>{t.settingsScreen.values.unreadable}</>
  if (metrics.status !== 'complete') return <Skeleton kind="short" />
  const median = inNodeReads(metrics.value.series)?.p50
  return <>{median === undefined ? t.settingsScreen.values.notMeasured : bound(median)}</>
}

export const speedRow: SettingsRow = {
  id: 'speed',
  icon: 'latency',
  group: 'connections',
  title: (t) => t.settingsScreen.rows.speed,
  about: (t) => t.settingsScreen.about.speed,
  useOffer,
  Value,
  Detail: () => <NodeSpeedSection isInRow />,
}
