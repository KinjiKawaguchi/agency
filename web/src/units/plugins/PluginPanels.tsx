import { lazy, Suspense, useState } from 'react'
import type { ChartUnit } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { attachableSpecs } from './attachable'
import { PluginPanel } from './PluginPanel'
import { usePluginSpecs, useUnitPlugins } from './useUnitPlugins'
import './plugins.css'
import '../../i18n/areas/unitPlugins'

const AddPluginSheet = lazy(() => import('./AddPluginSheet').then((module) => ({ default: module.AddPluginSheet })))

interface Props {
  org: string
  unit: string
  units: readonly ChartUnit[]
}

/**
 * The panels of a unit's plugins, the unit's own and those of the units above it, nearest first, and "＋ プラグインを足す" where the node lists a plugin that can be attached. Nothing for a
 * viewer who has none (not the owner, or a node without the capability), and nothing while they are asked.
 */
export function PluginPanels({ org, unit, units }: Props) {
  const { t } = useI18n()
  const read = useUnitPlugins(org, unit)
  const specs = usePluginSpecs()
  const [isAdding, setIsAdding] = useState(false)
  if (read.status === 'unknown') return <p className="muted plugin-unread" role="status">{t.unitPlugins.panel.unread}</p>
  if (read.status !== 'available') return null
  const canAdd = specs.status === 'available' && attachableSpecs(specs.value).length > 0
  const unitLabel = units.find((one) => one.id === unit)?.label ?? unit
  if (read.value.panels.length === 0 && !canAdd) return null
  return (
    <div className="plugin-panels">
      {read.value.panels.map((panel) => (
        <PluginPanel key={`${panel.unit}/${panel.plugin}`} org={org} panel={panel} unit={unit} units={units} />
      ))}
      {canAdd ? <button type="button" className="btn quiet plugin-add" onClick={() => setIsAdding(true)}>{t.unitPlugins.attach.add}</button> : null}
      {isAdding && specs.status === 'available' ? (
        <Suspense fallback={null}>
          <AddPluginSheet org={org} unit={unit} unitLabel={unitLabel} plugins={specs.value} onClose={() => setIsAdding(false)} />
        </Suspense>
      ) : null}
    </div>
  )
}
