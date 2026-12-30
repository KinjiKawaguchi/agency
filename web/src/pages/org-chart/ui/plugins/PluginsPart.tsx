import { lazy, Suspense, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { askAgain } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { attachableSpecs } from './attachable'
import { PluginRow } from './PluginRow'
import { usePluginSpecs, useUnitPlugins } from './useUnitPlugins'
import './plugins.css'
import '@/i18n/areas/unitPlugins'

const AddPluginSheet = lazy(() => askAgain(() => import('./AddPluginSheet')).then((module) => ({ default: module.AddPluginSheet })))

interface Props {
  org: string
  unit: string
  chart: OrgChart
  /** Whether the unit has targets of its own: one with none, whose plugins have rules, aims at keeping those, and the ⓘ says so. */
  hasTargets: boolean
}

/**
 * The plugins of a unit in a part of their own: a row for each, the unit's own and those of the units above it, nearest first, and the way to add one where the node lists a plugin that can be attached. Nothing for a
 * viewer who has none (not the owner, or a node without the capability), and nothing while they are asked.
 */
export function PluginsPart({ org, unit, chart, hasTargets }: Props) {
  const { t } = useI18n()
  const read = useUnitPlugins(org, unit)
  const specs = usePluginSpecs()
  const [isAdding, setIsAdding] = useState(false)
  if (read.status === 'unknown') return <Part title={t.unitPlugins.title} icon="plug"><p className="muted unit-plugin-unread" role="status">{t.unitPlugins.panel.unread}</p></Part>
  if (read.status !== 'available') return null
  const canAdd = specs.status === 'available' && attachableSpecs(specs.value).length > 0
  const unitLabel = chart.units.find((one) => one.id === unit)?.label ?? unit
  const { panels } = read.value
  if (panels.length === 0 && !canAdd) return null
  const isKeptByRules = !hasTargets && panels.some((panel) => panel.rules.length > 0)
  return (
    <Part title={t.unitPlugins.title} icon="plug" about={<>{t.unitPlugins.about}{isKeptByRules ? <> <span>{t.unitPlugins.rules.scope}</span></> : null}</>} end={canAdd ? <PlainButton look="outline" onClick={() => setIsAdding(true)}><Icon name="add" />{t.unitPlugins.attach.title}</PlainButton> : null}>
      {panels.length === 0 ? null : (
        <ul className="unit-plugin-list">
          {panels.map((panel) => (
            <PluginRow key={`${panel.unit}/${panel.plugin}`} org={org} panel={panel} unit={unit} chart={chart} />
          ))}
        </ul>
      )}
      {isAdding && specs.status === 'available' ? (
        <Suspense fallback={null}>
          <AddPluginSheet org={org} unit={unit} unitLabel={unitLabel} plugins={specs.value} onClose={() => setIsAdding(false)} />
        </Suspense>
      ) : null}
    </Part>
  )
}
