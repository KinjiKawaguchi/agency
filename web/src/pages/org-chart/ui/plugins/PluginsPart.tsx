import { lazy, Suspense, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { PluginSpec } from '@/api/calls/unitPlugins'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { askAgain } from '@/shared/lib/loading'
import { Info } from '@/shared/ui/info'
import { PlainButton } from '@/shared/ui/plain-button'
import { attachableSpecs, isAttachedTo } from './attachable'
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
  const [adding, setAdding] = useState<{ initial?: string }>()
  if (read.status === 'unknown') return <Part title={t.unitPlugins.title} icon="plug"><p className="muted unit-plugin-unread" role="status">{t.unitPlugins.panel.unread}</p></Part>
  if (read.status !== 'available') return null
  const attachable = specs.status === 'available' ? attachableSpecs(specs.value) : []
  const canAdd = attachable.length > 0
  const unitLabel = chart.units.find((one) => one.id === unit)?.label ?? unit
  const { panels } = read.value
  if (panels.length === 0 && !canAdd) return null
  const catalog = !hasTargets && panels.length === 0 ? attachable.filter((plugin) => !isAttachedTo(plugin, org, unit)) : []
  const isKeptByRules = !hasTargets && panels.some((panel) => panel.rules.length > 0)
  return (
    <Part title={t.unitPlugins.title} icon="plug" about={<>{t.unitPlugins.about}{isKeptByRules ? <> <span>{t.unitPlugins.rules.scope}</span></> : null}</>} end={canAdd ? <PlainButton look="outline" onClick={() => setAdding({})}><Icon name="add" />{t.unitPlugins.attach.title}</PlainButton> : null}>
      {catalog.length === 0 ? null : <PluginCatalog plugins={catalog} onChoose={(initial) => setAdding({ initial })} />}
      {panels.length === 0 ? null : (
        <ul className="unit-plugin-list">
          {panels.map((panel) => (
            <PluginRow key={`${panel.unit}/${panel.plugin}`} org={org} panel={panel} unit={unit} chart={chart} />
          ))}
        </ul>
      )}
      {adding !== undefined && specs.status === 'available' ? (
        <Suspense fallback={null}>
          <AddPluginSheet org={org} unit={unit} unitLabel={unitLabel} plugins={specs.value} initial={adding.initial} onClose={() => setAdding(undefined)} />
        </Suspense>
      ) : null}
    </Part>
  )
}

function PluginCatalog({ plugins, onChoose }: { plugins: readonly PluginSpec[]; onChoose: (id: string) => void }) {
  const { t } = useI18n()
  return (
    <>
      <div className="unit-goal-empty">
        <Icon name="target" />
        <h4>{t.unitPlugins.catalog.title}</h4>
        <p className="muted">{t.unitPlugins.catalog.detail}</p>
      </div>
      <ul className="unit-plugin-list unit-plugin-catalog">
        {plugins.map((plugin) => (
          <li key={plugin.id}>
            <div className="unit-plugin-line">
              <span className="unit-plugin-kind"><Icon name="plug" /></span>
              <b>{plugin.label}</b>
              <Info label={plugin.reads}>{plugin.reads}</Info>
              <PlainButton look="outline" aria-label={t.unitPlugins.attach.choose(plugin.label)} onClick={() => onChoose(plugin.id)}>
                <Icon name="add" />{t.unitPlugins.attach.submit}
              </PlainButton>
            </div>
            {plugin.outputLabels === undefined ? null : <div className="unit-plugin-output">
              {plugin.outputLabels.map((label, index) => <span key={index}>{label}</span>)}
            </div>}
          </li>
        ))}
      </ul>
    </>
  )
}
