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
import { BrokenMark, HeadBadge } from './badges'
import { PageBar } from './bar/PageBar'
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
  const [gearSlot, setGearSlot] = useState<HTMLElement | null>(null)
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
        <PageBar org={org} back={{ label: text.back }} />
        <div className="unit-body">
          <div className="empty">
            <Icon name="org" />
            <strong>{text.notFound.title}</strong>
            <p className="muted">{text.notFound.text}</p>
          </div>
        </div>
      </div>
    )
  }
  // The tab shown is drawn once it is known that the viewer may have it; a tab with no entry is an empty frame.
  const View = isReading || !tabs.includes(tab) ? undefined : TAB_VIEWS[tab]?.view
  return (
    <div className="unit-page">
      <PageBar
        org={org}
        back={{ label: text.back }}
        title={shown.label}
        place={<PlaceLine org={chart.label} way={treeOf(chart).pathOf(unit).slice(0, -1).map((one) => one.label)} name={shown.label} />}
        beside={
          <>
            {shown.team === undefined ? null : <span className="unit-gear" ref={setGearSlot} />}
            {/* The blocked work stands over the tab the page opens on, so that it is still being read is said there. */}
            {isReading || tab === first ? (
              <Suspense fallback={null}>
                <BlockedReading key={unit} chart={chart} unit={unit} />
              </Suspense>
            ) : null}
          </>
        }
        end={<Answers org={org} chart={chart} unit={shown} />}
      >
        {isReading ? (
          // Which tabs the viewer may have is not known yet: the row comes whole, in the order of the mock, once it is, so that no tab is put in among the others later.
          <div className="unit-tabbar" aria-hidden="true">
            <div className="unit-tabs unit-tabs-reading">
              <Skeleton kind="short" />
            </div>
          </div>
        ) : (
          <div className="unit-tabbar">
            <nav className="unit-tabs" aria-label={text.tabsLabel(shown.label)}>
              {tabs.map((one) => (
                <Link key={one} to="/org/{-$org}/{-$unit}" params={{ org, unit }} search={{ tab: one }} replace aria-current={one === tab ? 'page' : undefined}>
                  <Icon name={TAB_ICONS[one]} />
                  {text.tabs[one]}
                  {one === 'goal' && marked.has(unit) ? <BrokenMark /> : null}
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
      </PageBar>
      <div className="unit-body">
        <Suspense fallback={null}>
          <UnitSettings key={unit} org={org} chart={chart} unit={unit} gearSlot={gearSlot} />
        </Suspense>
        <div key={tab} className="unit-frame" role="region" aria-label={text.tabs[tab]}>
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
    </div>
  )
}

/** Who answers for the unit. */
function Answers({ org, chart, unit }: { org: string; chart: OrgChart; unit: OrgChart['units'][number] }) {
  const { t } = useI18n()
  const head = unit.head === undefined ? undefined : chart.members.find((member) => member.id === unit.head)
  if (head === undefined) return null
  return (
    <div className="unit-answers" role="group" aria-label={t.orgUnits.page.head(head.label)}>
      <WhoCard isPressed side="bottom" className="unit-answerer" who={memberNamed(org, head)}>
        <Face label={head.label} kind={head.kind === 'agent' ? 'agent' : 'human'} size="xs" />
        <span className="unit-name">{head.label}</span>
      </WhoCard>
      <HeadBadge isAlso={head.unit !== unit.id} sitsIn={chart.units.find((one) => one.id === head.unit)?.label} />
    </div>
  )
}
