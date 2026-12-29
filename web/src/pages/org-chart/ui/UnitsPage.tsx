import { useSuspenseQuery } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { Me, OrgChart } from '@/api/clientApi'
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
import { SeatCircle } from './SeatCircle'
import { WithSide } from './side/Side'
import { INDENT } from '../model/unitModel'
import { showsConvergence } from './convergence/access'
import { ConvergenceShape } from './convergence/ConvergenceShape'
import { PersonPageShape } from './person/PersonPageShape'
import { UnitPage, type AskedTask } from './UnitPage'
import { useMarkedUnits } from './plugins/useUnitPlugins'
import { UnitTree } from './tree/UnitTree'
import { tabOf, type UnitTab } from '../model/unitTabs'
import { useAgentStates } from '@/entities/presence'
import './units.css'
import './chartWhole.css'
import '@/i18n/areas/orgUnits'

/** The page of a member, and that of a seat, are read only once one is opened, so their files come then. */
const PersonPage = lazyPage(() => import('./person/PersonPage').then((module) => ({ default: module.PersonPage })), PersonPageShape)
const SeatPage = lazyPage(() => import('./SeatPage').then((module) => ({ default: module.SeatPage })))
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
  /** The task the tasks tab opens with (`?task=`), the member who holds it and whose page asked for it (`?heldBy=`) and the unit that page was opened from (`?via=`). */
  task?: unknown
  heldBy?: unknown
  via?: unknown
}

/** The shape of the tree while it is read: only the count is a value, so only it is a bar; the rows are bars of the real shape, a level apart. */
function UnitsSkeleton() {
  const { t } = useI18n()
  return (
    <Loading>
      <p className="units-count">
        <Skeleton kind="short" />
      </p>
      {[0, 1, 2, 1, 2].map((depth, index) => (
        <div key={index} style={{ padding: `10px 0 10px ${8 + depth * INDENT}px` }}>
          <Skeleton kind="short" />
        </div>
      ))}
      <span className="sr-only">{t.orgUnits.loading}</span>
    </Loading>
  )
}

/** How many seats no one has taken, after the count of members: nothing where the node does not say the seats, or the org has none. */
function SeatCount({ seats }: { seats: OrgChart['seats'] }) {
  const { t, fmt } = useI18n()
  if (seats === undefined || seats.length === 0) return null
  return (
    <span className="units-seats" title={t.orgUnits.notJoined}>
      <SeatCircle size={14} />
      <span aria-hidden="true">{fmt.integer(seats.length)}</span>
      <span className="sr-only">{t.orgUnits.seatsCount(seats.length)}</span>
    </span>
  )
}

/** What is open beside the trees, of the org the address names. */
interface Open {
  unit: string | undefined
  person: string | undefined
  seat: string | undefined
}

/** The tree of one org: how many units and participants it has, and the tree. An org with no unit says so where its tree would be. */
function OrgTree({ org, open, tab, onOpened }: { org: string; open: Open | undefined; tab: UnitTab; onOpened: () => void }) {
  const { t } = useI18n()
  const api = useApi()
  const navigate = useNavigate()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  const agentStates = useAgentStates(org)
  const marked = useMarkedUnits(org)
  if (chart.units.length === 0) return <NoUnits />
  const show = (unit: string | undefined, page: { person?: string; seat?: string }): void => {
    void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit }, search: { tab, ...page } })
    onOpened()
  }
  return (
    <>
      <p className="units-count">
        {t.orgUnits.count(chart.units.length, chart.members.length)}
        <SeatCount seats={chart.seats} />
      </p>
      <UnitTree
        org={org}
        chart={chart}
        agentStates={agentStates}
        marked={marked}
        selected={open?.unit}
        openedPerson={open?.person}
        openedSeat={open?.seat}
        onSelect={(unit) => show(unit, {})}
        onOpenPerson={(person, from) => show(from, { person })}
        onOpenSeat={(seat, from) => show(from, { seat })}
      />
    </>
  )
}

/** The page on the right: the person, the seat or the unit that is open, of the org the address names. */
function OpenPage({ org, open: { unit, person, seat }, tab, assignee, asked }: { org: string; open: Open; tab: UnitTab; assignee: string | undefined; asked: AskedTask }) {
  const api = useApi()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  if (person !== undefined) return <PersonPage org={org} chart={chart} unit={unit} member={person} />
  if (seat !== undefined) return <SeatPage org={org} chart={chart} unit={unit} seat={seat} />
  return unit === undefined ? <ChooseUnit /> : <UnitPage org={org} chart={chart} unit={unit} tab={tab} assignee={assignee} asked={asked} />
}

function ChooseUnit() {
  const { t } = useI18n()
  return (
    <div className="units-choose empty">
      <Icon name="org" />
      <p className="muted">{t.orgUnits.page.choose}</p>
    </div>
  )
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
  const isOpen = open.unit !== undefined || open.person !== undefined || open.seat !== undefined
  const { whole, toggle, leave } = useWhole(isOpen)
  const step = useRouterState({ select: (state) => state.location.state.__TSR_index })
  const detail = useStartAtTop(isOpen ? JSON.stringify([named, open.unit, open.person, open.seat, tab]) : undefined, step)
  const words = t.orgUnits.whole
  const sidebar = useSidebar(SIDEBARS.units)
  // Wide, the list and the page are side by side; on a phone one is shown at a time, the page once a unit is open.
  return (
    <div className="units-split" data-open={isOpen ? '' : undefined}>
      <Sidebar sidebar={sidebar} id="units-list">
        <div className="units-list">
          <WholeButton className="units-whole" isWhole={whole === 'list'} words={{ enter: words.chart, leave: words.leave }} onToggle={() => toggle('list')} />
          {over}
          {orgs.map((one) => (
            <section key={one.id} className="units-of-org" aria-label={isNamed ? one.label : undefined}>
              {isNamed ? <h2 className="units-org-name">{one.label}</h2> : null}
              <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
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
      <WithSide>
        <div ref={detail} className="units-detail">
          {named === undefined || !isOpen ? (
            <ChooseUnit />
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
    <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
      <OrgScreen {...props} />
    </Region>
  )
}

function OrgScreen({ head, org: named, unit, tab: namedTab, person: namedPerson, seat: namedSeat, assignee: namedAssignee, task, heldBy, via }: Props) {
  const org = textOf(named)
  const tab = tabOf(namedTab)
  const { t } = useI18n()
  const api = useApi()
  const { data: me } = useSuspenseQuery(meQuery(api))
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  const choice = useOrgChoice(me, 'org')
  // The orgs chosen, or every org; and the org whose unit is open, which stays drawn though the choice leaves it out.
  const shown = me.orgs.filter((one) => choice.shown.includes(one.id) || one.id === org)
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
        <Forest over={over} orgs={shown} isNamed={me.orgs.length > 1} named={org} open={{ unit, person: textOf(namedPerson), seat: textOf(namedSeat) }} tab={tab} assignee={textOf(namedAssignee)} asked={{ task: textOf(task), heldBy: textOf(heldBy), via: textOf(via) }} hasConvergence={showsConvergence(me, about)} />
      ) : (
        <OldNode />
      )}
    </section>
  )
}
