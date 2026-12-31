import { useSuspenseQuery } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { useContext, useEffect, type CSSProperties, type ReactNode } from 'react'
import type { Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { aboutQuery, meQuery } from '@/api/queries'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { OrgFilter } from '@/shared/OrgFilter'
import { useOrgChoice } from '@/shared/orgChoice'
import { lazyPage } from '@/shared/lib/lazyPage'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Sidebar, SIDEBARS, useSidebar } from '@/shared/sidebar'
import { useWhole, WholeButton } from '@/shared/whole'
import { useStartAtTop } from './bar/useStartAtTop'
import { useSliding } from './useSliding'
import { WithSide } from './side/WithSide'
import { INDENT } from '../model/unitModel'
import { showsConvergence } from './convergence/access'
import { ConvergenceShape } from './convergence/ConvergenceShape'
import { PersonPageShape } from './person/PersonPageShape'
import { UnitPage, type AskedTask } from './UnitPage'
import { useMarkedUnits } from './plugins/useUnitPlugins'
import { EditButton, Editing, SettingsSlot, useEditing } from './tree/Editable'
import { UnitTree } from './tree/UnitTree'
import { tabOf, type UnitTab } from '../model/unitTabs'
import { useAgentStates } from '@/entities/presence'
import './units.css'
import './chartWhole.css'
import '@/i18n/areas/orgUnits'

/** The page of a member, that of a seat and the settings of the org itself are read only once one is opened, so their files come then. */
const PersonPage = lazyPage(() => import('./person/PersonPage').then((module) => ({ default: module.PersonPage })), PersonPageShape)
const SeatPage = lazyPage(() => import('./SeatPage').then((module) => ({ default: module.SeatPage })))
const OrgSettings = lazyPage(() => import('./settings/OrgSettings').then((module) => ({ default: module.OrgSettings })))
/** Which version each node of an org holds is shown to the node's owner alone, under the tree, so nothing waits for its files. */
const convergence = onDemand(() => import('./convergence/OrgConvergence'))

/** A search parameter of the address that is text, or nothing: the address is the viewer's to write, so what is not text, or is empty, names nothing. */
const textOf = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

interface Props {
  /** The way to the other pages of the organization, over the trees, where the main menu does not show them. */
  head?: ReactNode
  /** The org to draw; the account's first when none is named. */
  org: unknown
  /** The unit that is open. */
  unit: string | undefined
  /** The tab the address names, if any. */
  tab: unknown
  /** The assignee the address narrows the tasks to (`?assignee=`), if any. */
  assignee?: unknown
  /** The member whose page is open, if the address names one. */
  person?: unknown
  /** The seat whose page is open, if the address names one. */
  seat?: unknown
  /** Whether the settings of the organization itself are open (`?settings=true`). A team, a person or a seat in the address goes before them. */
  settings?: unknown
  /** The task the tasks tab opens with (`?task=`), the member who holds it and whose page asked for it (`?heldBy=`) and the unit that page was opened from (`?via=`). */
  task?: unknown
  heldBy?: unknown
  via?: unknown
}

/** The shape of the tree while it is read: rows of a face and a name, a level apart. */
function UnitsSkeleton() {
  const { t } = useI18n()
  return (
    <Loading>
      {[0, 1, 1, 2, 2, 1, 2].map((depth, index) => (
        <div key={index} className="units-wait" style={{ paddingLeft: 12 + depth * INDENT }}>
          <Skeleton kind="box" />
          <Skeleton kind="short" />
        </div>
      ))}
      <span className="sr-only">{t.orgUnits.loading}</span>
    </Loading>
  )
}

/** What is open beside the trees, of the org the address names. */
interface Open {
  unit: string | undefined
  person: string | undefined
  seat: string | undefined
  /** The settings of the org itself. */
  isSettings: boolean
}

/** The tree of one org. An org with no unit says so where its tree would be. */
function OrgTree({ org, open, tab, onOpened }: { org: string; open: Open | undefined; tab: UnitTab; onOpened: () => void }) {
  const api = useApi()
  const navigate = useNavigate()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  const agentStates = useAgentStates(org)
  const marked = useMarkedUnits(org)
  const show = (unit: string | undefined, page: { person?: string; seat?: string; settings?: true }): void => {
    void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit }, search: { tab, ...page } })
    onOpened()
  }
  return (
    <UnitTree
      org={org}
      chart={chart}
      empty={chart.units.length === 0 ? <NoUnits /> : undefined}
      agentStates={agentStates}
      marked={marked}
      selected={open?.unit}
      openedPerson={open?.person}
      openedSeat={open?.seat}
      onSelect={(unit) => show(unit, {})}
      isOrgOpen={open?.isSettings === true}
      onOpenOrg={() => show(undefined, { settings: true })}
      onOpenPerson={(person, from) => show(from, { person })}
      onOpenSeat={(seat, from) => show(from, { seat })}
    />
  )
}

/** The page on the right: the person, the seat or the unit that is open, of the org the address names. */
function OpenPage({ org, open: { unit, person, seat }, tab, assignee, asked }: { org: string; open: Open; tab: UnitTab; assignee: string | undefined; asked: AskedTask }) {
  const api = useApi()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  if (person !== undefined) return <PersonPage org={org} chart={chart} unit={unit} member={person} />
  if (seat !== undefined) return <SeatPage org={org} chart={chart} unit={unit} seat={seat} />
  return unit === undefined ? null : <UnitPage org={org} chart={chart} unit={unit} tab={tab} assignee={assignee} asked={asked} />
}

/** The settings of an org itself. Closed, the chart has the page again. */
function OpenSettings({ org, tab }: { org: string; tab: UnitTab }) {
  const api = useApi()
  const navigate = useNavigate()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  return <OrgSettings key={org} org={org} chart={chart} leave={() => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: undefined }, search: { tab } })} />
}

/** What stands in the place of the tree of an org that has no unit. */
function NoUnits() {
  const { t } = useI18n()
  return (
    <div className="empty">
      <Icon name="org" />
      <strong>{t.orgUnits.empty.title}</strong>
      <p className="muted">{t.orgUnits.empty.text}</p>
    </div>
  )
}

interface ForestProps {
  /** What stands over the trees: the way to the other pages, and the orgs to choose from. */
  over: ReactNode
  /** The orgs to draw, each with its name, in the order of the account's list. */
  orgs: Me['orgs']
  /** Whether each tree has its org's name above it: an account of one org has nothing to tell its org from. */
  isNamed: boolean
  /** The org the address names, whose unit, person or seat is open. */
  named: string | undefined
  open: Open
  tab: UnitTab
  assignee: string | undefined
  asked: AskedTask
  /** Whether each tree has the versions of its org's definition under it: the node's owner's, on a node that serves them. */
  hasConvergence: boolean
}

/** Beside the page, the tree stays as it is when something is opened from it. */
const stay = (): void => undefined

/** One tree for each org shown, one under the other, each under its org's name; beside them, the page of the unit that is open (agency#2716). */
function Forest({ over, orgs, isNamed, named, open, tab, assignee, asked, hasConvergence }: ForestProps) {
  const { t } = useI18n()
  const editing = useContext(Editing)
  const team = editing?.team
  const isOpen = team !== undefined || named !== undefined && (open.unit !== undefined || open.person !== undefined || open.seat !== undefined || open.isSettings)
  const { whole, toggle, leave } = useWhole(isOpen)
  const request = useRouterState({ select: (state) => state.location.search.request })
  useEffect(() => { if (whole === 'list' && team !== undefined) leave() }, [whole, team, leave])
  const step = useRouterState({ select: (state) => state.location.state.__TSR_index })
  const detail = useStartAtTop(isOpen ? JSON.stringify([named, open.unit, open.person, open.seat, open.isSettings, tab]) : undefined, step)
  const words = t.orgUnits.whole
  const sidebar = useSidebar(SIDEBARS.units)
  const isSliding = useSliding(isOpen)
  // With nothing open the tree has the page. Open, wide, the list and the page are side by side; on a phone one is shown at a time, the page once a unit is open.
  return (
    <div className="units-split" data-open={isOpen ? '' : undefined} data-sliding={isSliding ? '' : undefined} style={{ '--list-w': `${sidebar.width}px` } as CSSProperties}>
      <Sidebar sidebar={sidebar} id="units-list" isAlone={!isOpen}>
        <div className="units-list" inert={team !== undefined}>
          <WholeButton className="units-whole" isWhole={whole === 'list'} words={{ enter: words.chart, leave: words.leave }} onToggle={() => toggle('list')} />
          {over}
          {orgs.map((one) => (
            <section key={one.id} className="units-of-org" aria-label={isNamed ? one.label : undefined}>
              {isNamed ? <h2 className="units-org-name">{one.label}</h2> : null}
              <Region what={t.orgUnits.what} skeleton={<>
                {editing?.roots.includes(one.id) && (!editing.org || editing.org === one.id) && <EditButton pending />}
                <UnitsSkeleton />
              </>} isPictured>
                <OrgTree org={one.id} open={named === one.id ? open : undefined} tab={tab} onOpened={whole === 'list' ? leave : stay} />
              </Region>
              {hasConvergence ? (
                <OnDemandPart source={convergence} shape={<ConvergenceShape />}>
                  {({ OrgConvergence }) => <OrgConvergence org={one.id} />}
                </OnDemandPart>
              ) : null}
            </section>
          ))}
        </div>
      </Sidebar>
      <WithSide isCovered={typeof request === 'string' && request !== ''}>
        <div ref={detail} className="units-detail">
          {team !== undefined ? <SettingsSlot kind="team" id={team} /> : named === undefined || !isOpen ? null : open.isSettings ? (
            <div className="team-slot">
              <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
                <OpenSettings org={named} tab={tab} />
              </Region>
            </div>
          ) : (
            <>
              {/* Not the page's own: it is there while the page is read and where it cannot be, since the list and the menu are away then. */}
              <div className="units-tools">
                <WholeButton isWhole={whole === 'page'} words={{ enter: words.page, leave: words.leave }} onToggle={() => toggle('page')} />
              </div>
              <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
                <OpenPage org={named} open={open} tab={tab} assignee={assignee} asked={asked} />
              </Region>
            </>
          )}
        </div>
      </WithSide>
    </div>
  )
}

/** What a node that does not list the capability `orgChart` says in place of the tree: it cannot give the org screen. */
function OldNode() {
  const { t } = useI18n()
  return (
    <div className="empty">
      <Icon name="home" />
      <strong>{t.orgUnits.oldNode.title}</strong>
      <p className="muted">{t.orgUnits.oldNode.text}</p>
    </div>
  )
}

/** The org screen: the tree of units of an org, the left side, and the page of the unit that is open, the right side (agency#1514). */
export function UnitsPage(props: Props) {
  const { t } = useI18n()
  // The account and what the node can do are read for the whole screen: a failed read is said here, and the menu and the rest of the app stay.
  return (
    <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />} isPictured>
      <OrgScreen {...props} />
    </Region>
  )
}

function OrgScreen({ head, org: named, unit, tab: namedTab, person: namedPerson, seat: namedSeat, assignee: namedAssignee, settings, task, heldBy, via }: Props) {
  const org = textOf(named)
  const person = textOf(namedPerson)
  const seat = textOf(namedSeat)
  const isSettings = settings === true && unit === undefined && person === undefined && seat === undefined
  const tab = tabOf(namedTab)
  const { t } = useI18n()
  const api = useApi()
  const { data: me } = useSuspenseQuery(meQuery(api))
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  const choice = useOrgChoice(me, 'org')
  const roots = me.orgs.filter(one => !me.guest && one.isRoot).map(one => one.id)
  const editing = useEditing(about.capabilities.includes('draftPresence'), roots)
  // The orgs chosen, or every org; and the org whose unit is open, which stays drawn though the choice leaves it out.
  const shown = me.orgs.filter((one) => choice.shown.includes(one.id) || one.id === org || one.id === editing.org)
  const over = (
    <>
      {head}
      <OrgFilter orgs={me.orgs} chosen={choice.chosen} label={t.orgUnits.chooseOrg} onChoose={choice.choose} className="units-orgs" />
    </>
  )
  const hasTrees = me.orgs.length > 0 && about.capabilities.includes('orgChart')
  return (
    <section className="units-page" aria-label={t.orgUnits.title}>
      <h1 className="sr-only">{t.orgUnits.title}</h1>
      {hasTrees ? null : over}
      {me.orgs.length === 0 ? (
        <NoUnits />
      ) : hasTrees ? (
        <Editing value={editing}>
          <Forest over={over} orgs={shown} isNamed={me.orgs.length > 1} named={org} open={{ unit, person, seat, isSettings }} tab={tab} assignee={textOf(namedAssignee)} asked={{ task: textOf(task), heldBy: textOf(heldBy), via: textOf(via) }} hasConvergence={showsConvergence(me, about)} />
        </Editing>
      ) : (
        <OldNode />
      )}
    </section>
  )
}
