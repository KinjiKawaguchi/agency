// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { ApiError } from '../../api/client'
import { useApi } from '../../api/context'
import { metricsQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { inNodeReads } from '../../metrics/latency'
import { NodeSpeedSection } from '../../metrics/NodeSpeedSection'
import { useBoundText } from '../../metrics/useBound'
import { Skeleton } from '../../shared/Skeleton'
import type { Offer, SettingsContext, SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

/** The period the list's value is about: the last day, as the section's first period is. */
const PERIOD_DAYS = 1

/** The node's speeds are the owner's: a node that refuses them to the viewer (403) leaves the row out, as it leaves out the section. */
function useOffer(context: SettingsContext): Offer {
  // A member hosted by the node is not offered the node's measurements, and is not to be seen asking for them.
  const metrics = useQuery({ ...metricsQuery(useApi(), PERIOD_DAYS), placeholderData: keepPreviousData, enabled: context.isMember })
  if (!context.isMember) return 'no'
  if (metrics.data !== undefined) return 'yes'
  if (metrics.error instanceof ApiError && metrics.error.status === 403) return 'no'
  return metrics.error === null ? 'loading' : 'yes'
}

/** The median of every read the node served in its own process over the last day, as the bucket's upper bound the node gave. */
function Value() {
  const { t } = useI18n()
  const { bound } = useBoundText()
  const metrics = useQuery(metricsQuery(useApi(), PERIOD_DAYS))
  if (metrics.data === undefined) return metrics.error === null ? <Skeleton kind="short" /> : <>{t.settingsScreen.values.unreadable}</>
  const median = inNodeReads(metrics.data.series)?.p50
  return <>{median === undefined ? t.settingsScreen.values.notMeasured : bound(median)}</>
}

export const speedRow: SettingsRow = {
  id: 'speed',
  group: 'connections',
  title: (t) => t.settingsScreen.rows.speed,
  about: (t) => t.settingsScreen.about.speed,
  useOffer,
  Value,
  Detail: () => <NodeSpeedSection isInRow />,
}
