import { useEffect, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { Panel } from '@/api/calls/unitPlugins'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { onDemand, OnDemandPart, whenIdle } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Fold } from '@/shared/ui/fold'
import { Info } from '@/shared/ui/info'
import { PlainButton } from '@/shared/ui/plain-button'
import { everyOf, isReference, partsOf, rulesToKeep, standingOf } from './panelRules'
import { PluginChange } from './PluginChange'
import { BrokenRule, RuleList } from './RuleLines'
import './plugins.css'
import '@/i18n/areas/part'
import '@/i18n/areas/unitPlugins'

// What draws tables and figures is fetched after the row, which needs none of it until it is opened.
const pluginParts = onDemand(() => import('./PluginParts'))

/** Whether the plugin shows something itself: by what it gave, until the files that draw it are here and say what of it can be drawn. They are asked for ahead of the press that opens the row. */
function useHasParts(panel: Panel): boolean {
  const [drawing, setDrawing] = useState(pluginParts.now)
  const isGiven = partsOf(panel).length > 0
  const isWanted = isGiven && drawing === undefined
  useEffect(() => (isWanted ? whenIdle(() => void pluginParts.load().then(() => setDrawing(pluginParts.now()), () => undefined)) : undefined), [isWanted])
  return drawing === undefined ? isGiven : drawing.isDrawn(panel)
}

interface Props {
  org: string
  panel: Panel
  /** The unit whose page it is. */
  unit: string
  chart: OrgChart
}

/** Why the plugin's answer is not a current one: it cannot be read ("cannot be read" alone for a reason this page does not know), or this is the last good one, with its time. */
function useStateLine(panel: Panel): { text: string; isStale: boolean } | undefined {
  const { t, fmt } = useI18n()
  const text = t.unitPlugins.panel
  const standing = standingOf(panel)
  if (standing.kind === 'unreadable') return { text: standing.reason === undefined ? text.unread : text.reasons[standing.reason], isStale: false }
  if (standing.kind === 'stale') return { text: standing.readAt === undefined ? text.staleUndated : text.stale(fmt.dateTime(standing.readAt)), isStale: true }
  return undefined
}

/**
 * One plugin of a unit: its name with what it reads, what is not as it should be (a rule that is not kept, an answer that is not current), and the way to change it. A press on the name
 * opens the other rules with their figures and what the plugin shows itself. One that is attached to a unit above says so, and is not changed here.
 */
export function PluginRow({ org, panel, unit, chart }: Props) {
  const [isOpen, setOpen] = useState(false)
  // What is inside is drawn once it was asked for, and stays, so that it can fold away.
  const [wasOpened, setWasOpened] = useState(false)
  const rules = rulesToKeep([panel])
  const foldedRules = rules.filter((one) => one.standing !== 'broken')
  const isWaiting = standingOf(panel).kind === 'waiting'
  const hasParts = useHasParts(panel)
  const state = useStateLine(panel)
  const hasMore = foldedRules.length > 0 || isWaiting || hasParts
  const toggle = (): void => {
    setWasOpened(true)
    setOpen(!isOpen)
  }
  return (
    <li className="unit-plugin-row" aria-label={panel.label}>
      <div className="unit-plugin-line">
        <PluginName panel={panel} unit={unit} chart={chart} isOpen={isOpen} onToggle={hasMore ? toggle : undefined} />
        {isReference(panel, unit) ? null : <PluginChange org={org} unit={unit} panel={panel} chart={chart} />}
      </div>
      {state === undefined ? null : <p className={state.isStale ? 'unit-plugin-stale' : 'muted unit-plugin-unread'}>{state.text}</p>}
      {rules.filter((one) => one.standing === 'broken').map((one) => (
        <BrokenRule key={one.rule.rule} one={one} />
      ))}
      {hasMore ? (
        <Fold isOpen={isOpen}>
          {wasOpened ? (
            <div className="unit-plugin-detail">
              {foldedRules.length === 0 ? null : <RuleList rules={foldedRules} />}
              {isWaiting ? (
                <Loading quiet>
                  <Skeleton kind="box" />
                </Loading>
              ) : null}
              {hasParts ? (
                <OnDemandPart source={pluginParts} shape={<Loading quiet><Skeleton kind="box" /></Loading>}>
                  {({ PluginParts }) => <PluginParts panel={panel} />}
                </OnDemandPart>
              ) : null}
            </div>
          ) : null}
        </Fold>
      ) : null}
    </li>
  )
}

function PluginName({ panel, unit, chart, isOpen, onToggle }: Omit<Props, 'org'> & { isOpen: boolean; onToggle?: (() => void) | undefined }) {
  const { t } = useI18n()
  const text = t.unitPlugins
  const every = everyOf(panel.everySeconds)
  return (
    <span className="unit-plugin-name">
      {onToggle !== undefined ? (
        <PlainButton look="bare" className="unit-plugin-open" aria-expanded={isOpen} onClick={onToggle}>
          <b>{panel.label}</b>
          <Icon name="back" />
        </PlainButton>
      ) : (
        <b>{panel.label}</b>
      )}
      <Info label={t.part.about(panel.label)}>{text.panel.about(panel.reads, text.panel.every[every.unit](every.count))}</Info>
      {isReference(panel, unit) ? <small className="muted">{text.from(chart.units.find((one) => one.id === panel.unit)?.label ?? panel.unit)}</small> : null}
    </span>
  )
}
