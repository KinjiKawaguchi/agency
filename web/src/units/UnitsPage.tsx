import { useSuspenseQuery } from '@tanstack/react-query'
import { Navigate, useNavigate } from '@tanstack/react-router'
import type { Me, OrgChart } from '../api/clientApi'
import { useApi } from '../api/context'
import { aboutQuery, meQuery } from '../api/queries'
import { orgChartQuery } from '../api/lazyQueries/chart'
import { useI18n } from '../i18n'
import { OrgFilter } from '../shared/OrgFilter'
import { useOrgChoice } from '../shared/orgChoice'
import { Region } from '../shared/Region'
import { Loading, Skeleton } from '../shared/Skeleton'
import { Sidebar } from '../shared/sidebar/Sidebar'
import { SIDEBARS } from '../shared/sidebar/sidebars'
import { useSidebar } from '../shared/sidebar/useSidebar'
import { SeatCircle } from './SeatCircle'
import { INDENT } from './unitModel'
import { showsConvergence } from './convergence/access'
import { OrgConvergence } from './convergence/OrgConvergence'
import { PersonPage } from './person/PersonPage'
import { UnitPage, type AskedTask } from './UnitPage'
import { useMarkedUnits } from './plugins/useUnitPlugins'
import { UnitTree } from './UnitTree'
import { tabOf, type UnitTab } from './unitTabs'
import { useAgentStates } from './useAgentStates'
import './units.css'
import '../i18n/areas/orgUnits'

/** A search parameter of the address that is text, or nothing: the address is the viewer's to write, so what is not text, or is empty, names nothing. */
const textOf = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

interface Props {
  /** The org to draw; the account's first when none is named. */
  org: unknown
  /** The unit that is open. */
  unit: string | undefined
  /** The tab the address names, if any. */
  tab: unknown
  /** The unit an old address named in its search (`?unit=` or `?team=`) without naming the org: it is opened in the account's first org. */
  legacyUnit?: string | undefined
  /** The assignee the address narrows the tasks to (`?assignee=`), if any. */
  assignee?: unknown
  /** The member whose page is open, if the address names one. */
  person?: unknown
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

/** The tree of one org: how many units and participants it has, and the tree. An org with no unit says so where its tree would be. */
function OrgTree({ org, selected, person, tab }: { org: string; selected: string | undefined; person: string | undefined; tab: UnitTab }) {
  const { t } = useI18n()
  const api = useApi()
  const navigate = useNavigate()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  const agentStates = useAgentStates(org)
  const marked = useMarkedUnits(org)
  if (chart.units.length === 0) {
    return (
      <div className="empty">
        <strong>{t.orgUnits.empty.title}</strong>
        <p className="muted">{t.orgUnits.empty.text}</p>
      </div>
    )
  }
  return (
    <>
      <p className="units-count">
        {t.orgUnits.count(chart.units.length, chart.members.length)}
        <SeatCount seats={chart.seats} />
      </p>
      <UnitTree org={org} chart={chart} agentStates={agentStates} marked={marked} selected={selected} openedPerson={person} onSelect={(next) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: next }, search: { tab } })} onOpenPerson={(member, from) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: from }, search: { tab, person: member } })} />
    </>
  )
}

/** The page on the right: the person or the unit that is open, of the org the address names. */
function OpenPage({ org, unit, tab, person, assignee, asked }: { org: string; unit: string | undefined; tab: UnitTab; person: string | undefined; assignee: string | undefined; asked: AskedTask }) {
  const api = useApi()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  if (person !== undefined) return <PersonPage org={org} chart={chart} unit={unit} member={person} />
  return unit === undefined ? <ChooseUnit /> : <UnitPage org={org} chart={chart} unit={unit} tab={tab} assignee={assignee} asked={asked} />
}

function ChooseUnit() {
  const { t } = useI18n()
  return <p className="muted units-choose">{t.orgUnits.page.choose}</p>
}

interface ForestProps {
  /** The orgs to draw, each with its name, in the order of the account's list. */
  orgs: Me['orgs']
  /** Whether each tree has its org's name above it: an account of one org has nothing to tell its org from. */
  isNamed: boolean
  /** The org the address names, whose unit or person is open. */
  open: string | undefined
  unit: string | undefined
  tab: UnitTab
  person: string | undefined
  assignee: string | undefined
  asked: AskedTask
  /** Whether each tree has the versions of its org's definition under it: the node's owner's, on a node that serves them. */
  hasConvergence: boolean
}

/** One tree for each org shown, one under the other, each under its org's name; beside them, the page of the unit that is open (agency#2716). */
function Forest({ orgs, isNamed, open, unit, tab, person, assignee, asked, hasConvergence }: ForestProps) {
  const { t } = useI18n()
  const isOpen = unit !== undefined || person !== undefined
  const sidebar = useSidebar(SIDEBARS.units)
  // Wide, the list and the page are side by side; on a phone one is shown at a time, the page once a unit is open.
  return (
    <div className="units-split" data-open={isOpen ? '' : undefined}>
      <Sidebar sidebar={sidebar} id="units-list">
        <div className="units-list">
          {orgs.map((one) => (
            <section key={one.id} className="units-of-org" aria-label={isNamed ? one.label : undefined}>
              {isNamed ? <h2 className="units-org-name">{one.label}</h2> : null}
              <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
                <OrgTree org={one.id} selected={open === one.id ? unit : undefined} person={open === one.id ? person : undefined} tab={tab} />
              </Region>
              {hasConvergence ? <OrgConvergence org={one.id} /> : null}
            </section>
          ))}
        </div>
      </Sidebar>
      <div className="units-detail">
        {open === undefined || !isOpen ? (
          <ChooseUnit />
        ) : (
          <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
            <OpenPage org={open} unit={unit} tab={tab} person={person} assignee={assignee} asked={asked} />
          </Region>
        )}
      </div>
    </div>
  )
}

/** What a node that does not list the capability `orgChart` says in place of the tree: it cannot give the org screen. */
function OldNode() {
  const { t } = useI18n()
  return (
    <div className="empty">
      <strong>{t.orgUnits.oldNode.title}</strong>
      <p className="muted">{t.orgUnits.oldNode.text}</p>
    </div>
  )
}

/** The org screen: the tree of units of an org, the left side, and the page of the unit that is open, the right side (agency#1514). */
export function UnitsPage({ org: named, unit, tab: namedTab, legacyUnit, person: namedPerson, assignee: namedAssignee, task, heldBy, via }: Props) {
  const org = textOf(named)
  const tab = tabOf(namedTab)
  const { t } = useI18n()
  const api = useApi()
  const { data: me } = useSuspenseQuery(meQuery(api))
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  const choice = useOrgChoice(me, 'org')
  const first = me.orgs[0]?.id
  // An old address that names a unit and no org is the first org's.
  if (org === undefined && legacyUnit !== undefined && first !== undefined) return <Navigate to="/org/{-$org}/{-$unit}" params={{ org: first, unit: legacyUnit }} search={{ tab, ...(textOf(namedPerson) === undefined ? {} : { person: textOf(namedPerson) }) }} replace />
  // The orgs chosen, or every org; and the org whose unit is open, which stays drawn though the choice leaves it out.
  const shown = me.orgs.filter((one) => choice.shown.includes(one.id) || one.id === org)
  return (
    <section className="units-page" aria-label={t.orgUnits.title}>
      <h1 className="sr-only">{t.orgUnits.title}</h1>
      <OrgFilter orgs={me.orgs} chosen={choice.chosen} label={t.orgUnits.chooseOrg} onChoose={choice.choose} className="units-orgs" />
      {me.orgs.length === 0 ? (
        <div className="empty">
          <strong>{t.orgUnits.empty.title}</strong>
          <p className="muted">{t.orgUnits.empty.text}</p>
        </div>
      ) : about.capabilities.includes('orgChart') ? (
        <Forest orgs={shown} isNamed={me.orgs.length > 1} open={org} unit={unit} tab={tab} person={textOf(namedPerson)} assignee={textOf(namedAssignee)} asked={{ task: textOf(task), heldBy: textOf(heldBy), via: textOf(via) }} hasConvergence={showsConvergence(me, about)} />
      ) : (
        <OldNode />
      )}
    </section>
  )
}
