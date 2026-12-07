import type { ChartUnit } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { PluginPanel } from './PluginPanel'
import { useUnitPlugins } from './useUnitPlugins'
import './plugins.css'
import '../../i18n/areas/unitPlugins'

interface Props {
  org: string
  unit: string
  units: readonly ChartUnit[]
}

/** The panels of a unit's plugins, the unit's own and those of the units above it, nearest first. Nothing for a viewer who has none, and nothing while they are asked. */
export function PluginPanels({ org, unit, units }: Props) {
  const { t } = useI18n()
  const read = useUnitPlugins(org, unit)
  if (read.status === 'unknown') return <p className="muted plugin-unread" role="status">{t.unitPlugins.panel.unread}</p>
  if (read.status !== 'available' || read.value.panels.length === 0) return null
  return (
    <div className="plugin-panels">
      {read.value.panels.map((panel) => (
        <PluginPanel key={`${panel.unit}/${panel.plugin}`} panel={panel} unit={unit} units={units} />
      ))}
    </div>
  )
}
