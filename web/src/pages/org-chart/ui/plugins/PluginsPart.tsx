import { lazy, Suspense, useState } from 'react'
import type { ChartUnit } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { askAgain } from '@/shared/lib/loading'
import { attachableSpecs } from './attachable'
import { PluginPanel } from './PluginPanel'
import { usePluginSpecs, useUnitPlugins } from './useUnitPlugins'
import './plugins.css'
import '@/i18n/areas/unitPlugins'

const AddPluginSheet = lazy(() => askAgain(() => import('./AddPluginSheet')).then((module) => ({ default: module.AddPluginSheet })))

interface Props {
  org: string
  unit: string
  units: readonly ChartUnit[]
}

/**
 * The plugins of a unit in a part of their own: a panel for each, the unit's own and those of the units above it, nearest first, and "＋ プラグインを足す" where the node lists a plugin that can be attached. Nothing for a
 * viewer who has none (not the owner, or a node without the capability), and nothing while they are asked.
 */
export function PluginsPart({ org, unit, units }: Props) {
  const { t } = useI18n()
  const read = useUnitPlugins(org, unit)
  const specs = usePluginSpecs()
  const [isAdding, setIsAdding] = useState(false)
  if (read.status === 'unknown') return <Part title={t.unitPlugins.title} icon="plug"><p className="muted plugin-unread" role="status">{t.unitPlugins.panel.unread}</p></Part>
  if (read.status !== 'available') return null
  const canAdd = specs.status === 'available' && attachableSpecs(specs.value).length > 0
  const unitLabel = units.find((one) => one.id === unit)?.label ?? unit
  if (read.value.panels.length === 0 && !canAdd) return null
  return (
    <Part title={t.unitPlugins.title} icon="plug" className="plugin-panels" end={canAdd ? <button type="button" className="btn" onClick={() => setIsAdding(true)}>{t.unitPlugins.attach.add}</button> : null}>
      {read.value.panels.map((panel) => (
        <PluginPanel key={`${panel.unit}/${panel.plugin}`} org={org} panel={panel} unit={unit} units={units} />
      ))}
      {isAdding && specs.status === 'available' ? (
        <Suspense fallback={null}>
          <AddPluginSheet org={org} unit={unit} unitLabel={unitLabel} plugins={specs.value} onClose={() => setIsAdding(false)} />
        </Suspense>
      ) : null}
    </Part>
  )
}
