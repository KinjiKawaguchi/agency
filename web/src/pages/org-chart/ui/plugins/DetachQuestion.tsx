import { useMutation, useQueryClient } from '@tanstack/react-query'
import type { OrgChart } from '@/api/clientApi'
import { unitPluginsCalls } from '@/api/calls/unitPlugins'
import { useApi } from '@/api/context'
import { kpiSourcesQuery } from '@/api/lazyQueries/kpiSources'
import { unitPluginsKeyOf } from '@/api/lazyQueries/unitPlugins'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'
import { useRead } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { ConfirmDialog } from '@/shared/ui/confirm-dialog'
import '@/i18n/areas/unitPlugins'

export interface DetachQuestionProps {
  org: string
  unit: string
  plugin: string
  /** The plugin's name. */
  label: string
  chart: OrgChart
  isOpen: boolean
  onClose: () => void
}

type Stops = readonly string[] | 'reading' | 'unread'

/** The numbers that this attachment gives, by their names: none for a node that links no number to a plugin, `reading` until the node has said, and `unread` where it could not be read. */
function useStops({ org, unit, plugin, chart }: DetachQuestionProps): Stops {
  const links = useCapability('kpiSources')
  const isLinking = completeOf(links) === true
  const sources = useRead({ ...kpiSourcesQuery(useApi(), org), enabled: isLinking })
  if (links.status === 'unreadable' || sources.status === 'unreadable') return 'unread'
  if (links.status !== 'complete') return 'reading'
  if (!isLinking) return []
  if (sources.status !== 'complete') return 'reading'
  return sources.value.filter((one) => one.unit === unit && one.plugin === plugin).map((one) => chart.kpis?.find((kpi) => kpi.id === one.kpi)?.label ?? one.kpi)
}

/** What goes with it: its settings here, and the numbers that stop, where any does. */
function Goes({ stops }: { stops: Stops }) {
  const { t } = useI18n()
  const text = t.unitPlugins.attach
  if (stops === 'reading') return <>{text.settingsGo}<Loading quiet><Skeleton kind="short" /></Loading></>
  if (stops === 'unread') return text.settingsAnd(text.stopsUnread)
  return stops.length === 0 ? text.settingsGo : text.settingsAnd(text.stops(stops))
}

/**
 * Asks before a plugin is taken away from the unit it is attached to, and says what goes with it: how it is set here, and the numbers that stop. The node answers the same when it was not
 * attached, so a second press does no harm.
 */
export function DetachQuestion(props: DetachQuestionProps) {
  const { org, unit, plugin, label, chart, isOpen, onClose } = props
  const { t } = useI18n()
  const text = t.unitPlugins.attach
  const api = useApi()
  const client = useQueryClient()
  const stops = useStops(props)
  const detach = useMutation({
    mutationFn: () => api.calls(unitPluginsCalls).detachPlugin(org, unit, plugin),
    onSuccess: async () => {
      await Promise.all([client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) }), client.invalidateQueries({ queryKey: kpiSourcesQuery(api, org).queryKey })])
      onClose()
    },
    retry: false,
  })
  const close = (): void => {
    detach.reset()
    onClose()
  }
  return (
    <ConfirmDialog
      isOpen={isOpen}
      onClose={close}
      title={text.ask(chart.units.find((one) => one.id === unit)?.label ?? unit, label)}
      words={{ confirm: text.detach, cancel: text.cancel, pending: text.detaching }}
      onConfirm={() => detach.mutate()}
      isPending={detach.isPending}
      canConfirm={stops !== 'reading'}
      {...(detach.error === null ? {} : { problem: writeFailureText(t, text.detachFailed, detach.error) })}
    >
      <Goes stops={stops} />
    </ConfirmDialog>
  )
}
