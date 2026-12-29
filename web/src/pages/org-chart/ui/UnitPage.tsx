import { Link, useNavigate } from '@tanstack/react-router'
import { lazy, Suspense, useEffect, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { memberNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { Face } from '@/people/Face'
import { Skeleton } from '@/shared/Skeleton'
import { askAgain } from '@/shared/lib/loading'
import { HeadBadge } from './badges'
import { PlaceLine } from './place/PlaceLine'
import { HEAD_ACTIONS, TAB_VIEWS, type TabAccess, type TabProps } from './tabs'
import { useMarkedUnits } from './plugins/useUnitPlugins'
import { treeOf } from '../model/unitModel'
import { UNIT_TABS, type UnitTab } from '../model/unitTabs'
import './units.css'
import '@/i18n/areas/orgUnits'

// Each is drawn only for some units or some viewers, and is fetched after the page.
const UnitBlocked = lazy(() => askAgain(() => import('./blocked/UnitBlocked')))
const BlockedReading = lazy(() => askAgain(() => import('./blocked/UnitBlocked')).then((module) => ({ default: module.BlockedReading })))
const UnitSettings = lazy(() => askAgain(() => import('./settings/UnitSettings')))

interface Props {
  org: string
  chart: OrgChart
  /** The unit whose page it is. */
  unit: string
  tab: UnitTab
  /** The assignee the address narrows the tasks to, if any. */
  assignee?: string | undefined
  /** The task the address asks the tasks tab to open, and the page of a member that asked for it. */
  asked?: AskedTask | undefined
}

/** `?task=` (a task's key), `?heldBy=` (the member who holds it, whose page asked for it) and `?via=` (the unit that page was opened from). */
export interface AskedTask {
  task: string | undefined
  heldBy: string | undefined
  via: string | undefined
}

/** The drawing beside the name of each tab. */
const TAB_ICONS: Readonly<Record<UnitTab, IconName>> = { tasks: 'tasks', budget: 'budget', goal: 'target' }

const everyone = (): TabAccess => 'available'

/** How long the row waits for the answers: a read that is slow does not leave it a bar for good, the tabs it has not heard of come in, and each shows its own state. */
const WAIT_MS = 6000

/**
 * What each tab needs, asked of its entry in the registry in the tabs' fixed order (so the hooks are called in the same order each time): the tabs the viewer
 * may have, in order, and whether every answer is in.
 */
function useTabs(props: TabProps): { shown: readonly UnitTab[]; isReading: boolean } {
  const access = UNIT_TABS.map((one) => (TAB_VIEWS[one]?.useAccess ?? everyone)(props))
  const [isLate, setIsLate] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setIsLate(true), WAIT_MS)
    return () => clearTimeout(timer)
  }, [])
  const isReading = !isLate && access.includes('loading')
  // Only a node that says no hides a tab: one that has not answered yet (late) or failed to is kept, and its frame says what is the matter.
  return { shown: UNIT_TABS.filter((_, index) => access[index] !== 'none'), isReading }
}

/**
 * The page of one unit, the right side of the org screen: its name, its head, and the tabs of what the unit has. Each tab is an empty frame until the
 * slice of the screen that fills it (tasks, budget, goal), so the page never shows a value the node has not given.
 */
export function UnitPage({ org, chart, unit, tab, assignee, asked }: Props) {
  const { t } = useI18n()
  const navigate = useNavigate()
  const text = t.orgUnits.page
  const { shown: tabs, isReading } = useTabs({ org, chart, unit })
  // The tree has asked for these: the mark of a rule that is not kept stands on the tab that says which.
  const marked = useMarkedUnits(org)
  // The address names a tab the viewer may not have, now that every answer is in: the first they may have is shown instead, and the address says so.
  const first = tabs[0]
  const isHidden = !isReading && !tabs.includes(tab) && first !== undefined
  useEffect(() => {
    if (isHidden) void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit }, search: { tab: first }, replace: true })
  }, [isHidden, navigate, unit, org, first])
  const shown = chart.units.find((one) => one.id === unit)
  const asker = asked?.heldBy === undefined ? undefined : chart.members.find((one) => one.id === asked.heldBy)
  const opening = asked?.task === undefined || asker === undefined ? undefined : { task: asked.task, back: { label: asker.label, go: () => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: asked.via }, search: { person: asker.id } }) } }
  if (shown === undefined) {
    return (
      <div className="unit-page">
        <BackToUnits org={org} />
        <div className="empty">
          <Icon name="org" />
          <strong>{text.notFound.title}</strong>
          <p className="muted">{text.notFound.text}</p>
        </div>
      </div>
    )
  }
  // The tab shown is drawn once it is known that the viewer may have it; a tab with no entry is an empty frame.
  const View = isReading || !tabs.includes(tab) ? undefined : TAB_VIEWS[tab]?.view
  return (
    <div className="unit-page">
      <BackToUnits org={org} />
      {/* The blocked work stands over the tab the page opens on, so that it is still being read is said there. */}
      <UnitHead org={org} chart={chart} unit={shown} isOverBlocked={isReading || tab === first} />
      {isReading ? (
        // Which tabs the viewer may have is not known yet: the row comes whole, in the order of the mock, once it is, so that no tab is put in among the others later.
        <div className="unit-tabs unit-tabs-reading" aria-hidden="true">
          <Skeleton kind="short" />
        </div>
      ) : (
        <div className="unit-tabbar">
          <nav className="unit-tabs" aria-label={text.tabsLabel(shown.label)}>
            {tabs.map((one) => (
              <Link key={one} to="/org/{-$org}/{-$unit}" params={{ org, unit }} search={{ tab: one }} replace aria-current={one === tab ? 'page' : undefined}>
                <Icon name={TAB_ICONS[one]} />
                {text.tabs[one]}
                {one === 'goal' && marked.has(unit) ? <span className="unit-mark" role="img" title={t.orgUnits.brokenRule.title} aria-label={t.orgUnits.brokenRule.label}>!</span> : null}
              </Link>
            ))}
          </nav>
          <div className="unit-actions" role="group" aria-label={text.actionsLabel(shown.label)}>
            <Suspense fallback={null}>
              {HEAD_ACTIONS.filter((one) => tabs.includes(one.tab)).map(({ tab: owner, view: Action }) => (
                <Action key={owner} org={org} chart={chart} unit={unit} />
              ))}
            </Suspense>
          </div>
        </div>
      )}
      <div className="unit-frame" role="region" aria-label={text.tabs[tab]}>
        {View === undefined || tab !== first ? null : (
          <Suspense fallback={null}>
            <UnitBlocked key={unit} chart={chart} unit={unit} />
          </Suspense>
        )}
        {View === undefined ? null : (
          <Suspense fallback={null}>
            <View
              org={org}
              chart={chart}
              unit={unit}
              assignee={assignee}
              opening={tab === 'tasks' ? opening : undefined}
              onAssignee={(next) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit }, search: { tab, ...(next === undefined ? {} : { assignee: next }) }, replace: true })}
            />
          </Suspense>
        )}
      </div>
    </div>
  )
}

/** The name of the unit, where it is in the org, its settings for a viewer who has any, and the one who answers for it. */
function UnitHead({ org, chart, unit, isOverBlocked }: { org: string; chart: OrgChart; unit: OrgChart['units'][number]; isOverBlocked: boolean }) {
  const { t } = useI18n()
  const head = unit.head === undefined ? undefined : chart.members.find((member) => member.id === unit.head)
  const above = treeOf(chart).pathOf(unit.id).slice(0, -1)
  const [gearSlot, setGearSlot] = useState<HTMLElement | null>(null)
  return (
    <header className="unit-head">
      <div className="unit-title">
        <div className="unit-name-line">
          <h2>{unit.label}</h2>
          {unit.team === undefined ? null : <span className="unit-gear" ref={setGearSlot} />}
          {isOverBlocked ? (
            <Suspense fallback={null}>
              <BlockedReading key={unit.id} chart={chart} unit={unit.id} />
            </Suspense>
          ) : null}
        </div>
        <PlaceLine org={chart.label} way={above.map((one) => one.label)} name={unit.label} />
      </div>
      <Suspense fallback={null}>
        <UnitSettings key={unit.id} org={org} chart={chart} unit={unit.id} gearSlot={gearSlot} />
      </Suspense>
      {head === undefined ? null : (
        <div className="unit-answers" role="group" aria-label={t.orgUnits.page.head(head.label)}>
          <WhoCard isPressed side="bottom" className="unit-answerer" who={memberNamed(org, head)}>
            <Face label={head.label} kind={head.kind === 'agent' ? 'agent' : 'human'} size="xs" />
            <span className="unit-name">{head.label}</span>
          </WhoCard>
          <HeadBadge isAlso={head.unit !== unit.id} sitsIn={chart.units.find((one) => one.id === head.unit)?.label} />
        </div>
      )}
    </header>
  )
}

/** On a phone the page is a screen of its own, and this goes back to the list; wide, the list is beside it and this is not drawn. */
function BackToUnits({ org }: { org: string }) {
  const { t } = useI18n()
  return (
    <Link className="unit-back" to="/org/{-$org}/{-$unit}" params={{ org, unit: undefined }}>
      ‹ {t.orgUnits.page.back}
    </Link>
  )
}
