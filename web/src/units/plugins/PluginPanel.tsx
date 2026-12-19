import { lazy, Suspense, useState } from 'react'
import type { ChartUnit } from '../../api/clientApi'
import type { Panel } from '../../api/calls/unitPlugins'
import { modelOf } from '../../desk/inbox/explanation/model'
import { ExplanationView } from '../../desk/inbox/explanation/ExplanationView'
import { useI18n } from '../../i18n'
import { WithoutLinks } from '../../links/LinkedText'
import { Loading, Skeleton } from '../../shared/Skeleton'
import { DetachButton } from './DetachButton'
import { everyOf, isReference, partsOf, standingOf } from './panelRules'
import { draftOf } from './settingsDraft'
import type { Explanation } from '../../api/teamview'
import './plugins.css'
import '../../desk/inbox/explanation/explanation.css'
import '../../i18n/areas/unitPlugins'

const PluginSettingsSheet = lazy(() => import('./PluginSettingsSheet').then((module) => ({ default: module.PluginSettingsSheet })))

interface Props {
  org: string
  panel: Panel
  /** The unit whose page it is. */
  unit: string
  units: readonly ChartUnit[]
}

/**
 * The body of a panel: the plugin's parts for a current answer, the last good one under a notice that says when it was read (never drawn as current), a bar while the first read has
 * not ended, and the node's reason when it cannot be read ("cannot be read" alone for a reason this page does not know).
 */
function PanelBody({ panel }: { panel: Panel }) {
  const { t, fmt } = useI18n()
  const text = t.unitPlugins.panel
  const standing = standingOf(panel)
  if (standing.kind === 'waiting') {
    return (
      <Loading quiet>
        <Skeleton kind="box" />
      </Loading>
    )
  }
  if (standing.kind === 'unreadable') return <p className="muted plugin-unread">{standing.reason === undefined ? text.unread : text.reasons[standing.reason]}</p>
  const stale = standing.kind === 'stale' ? <p className="plugin-stale">{standing.readAt === undefined ? text.staleUndated : text.stale(fmt.dateTime(standing.readAt))}</p> : null
  const model = modelOf({ parts: partsOf(panel) } as unknown as Explanation)
  return (
    <>
      {stale}
      {model === undefined ? null : (
        <WithoutLinks>
          <ExplanationView model={model} author={panel.label} />
        </WithoutLinks>
      )}
    </>
  )
}

/** One plugin's panel on a unit's 状態 tab: its name, what it reads and how often, the rules it keeps, and its body. */
export function PluginPanel({ org, panel, unit, units }: Props) {
  const { t } = useI18n()
  const text = t.unitPlugins
  // The panel the sheet was opened on: a save is checked against it, not against what the panel is by then.
  const [opened, setOpened] = useState<Panel>()
  const draft = draftOf(panel, unit)
  const every = everyOf(panel.everySeconds)
  const attachedTo = units.find((one) => one.id === panel.unit)?.label ?? panel.unit
  const meta = [text.panel.kind, panel.reads, text.panel.every[every.unit](every.count), ...(isReference(panel, unit) ? [text.from(attachedTo)] : [])]
  return (
    <section className="plugin-panel" aria-label={panel.label}>
      <div className="plugin-top">
        <h3>{panel.label}</h3>
        <span className="muted plugin-meta">{meta.join(' · ')}</span>
        {isReference(panel, unit) ? null : (
          <span className="plugin-acts">
            {draft === undefined ? null : <button type="button" className="btn quiet" onClick={() => setOpened(panel)}>{text.settings.open}</button>}
            <DetachButton org={org} unit={unit} plugin={panel.plugin} />
          </span>
        )}
      </div>
      {panel.rules.length === 0 ? null : <p className="muted plugin-rules-line">{text.panel.rules(panel.rules.map((rule) => rule.label))}</p>}
      <PanelBody panel={panel} />
      {opened === undefined ? null : <OpenedSheet org={org} unit={unit} opened={opened} onClose={() => setOpened(undefined)} />}
    </section>
  )
}

/** The sheet of a panel, from the draft of the panel it was opened on (never one that is not offered). */
function OpenedSheet({ org, unit, opened, onClose }: { org: string; unit: string; opened: Panel; onClose: () => void }) {
  const draft = draftOf(opened, unit)
  if (draft === undefined) return null
  return (
    <Suspense fallback={null}>
      <PluginSettingsSheet org={org} unit={unit} opened={opened} draft={draft} onClose={onClose} />
    </Suspense>
  )
}
