import { useSuspenseQuery } from '@tanstack/react-query'
import { Navigate, useNavigate } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { aboutQuery, meQuery } from '../api/queries'
import { orgChartQuery } from '../api/lazyQueries/chart'
import { useI18n } from '../i18n'
import { Region } from '../shared/Region'
import { Loading, Skeleton } from '../shared/Skeleton'
import { INDENT } from './unitModel'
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

function UnitsOfOrg({ org, unit, tab, person, assignee, asked }: { org: string; unit: string | undefined; tab: UnitTab; person: string | undefined; assignee: string | undefined; asked: AskedTask }) {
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
  // Wide, the list and the page are side by side; on a phone one is shown at a time, the page once a unit is open.
  return (
    <div className="units-split" data-open={unit === undefined && person === undefined ? undefined : ''}>
      <div className="units-list">
        <p className="units-count">{t.orgUnits.count(chart.units.length, chart.members.length)}</p>
        <UnitTree org={org} chart={chart} agentStates={agentStates} marked={marked} selected={unit} openedPerson={person} onSelect={(next) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: next }, search: { tab } })} onOpenPerson={(member, from) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit: from }, search: { tab, person: member } })} />
      </div>
      <div className="units-detail">
        {person !== undefined ? <PersonPage org={org} chart={chart} unit={unit} member={person} /> : unit === undefined ? <p className="muted units-choose">{t.orgUnits.page.choose}</p> : <UnitPage org={org} chart={chart} unit={unit} tab={tab} assignee={assignee} asked={asked} />}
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

/** The org to draw is chosen here for as long as the tree has one root: with 2+ orgs, a select above the tree; the address names the org and the unit. */
function OrgSelect({ orgs, value }: { orgs: ReadonlyArray<{ id: string; label: string }>; value: string }) {
  const { t } = useI18n()
  const navigate = useNavigate()
  if (orgs.length < 2) return null
  return (
    <label className="units-org">
      <span>{t.orgUnits.chooseOrg}</span>
      <select value={value} onChange={(event) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org: event.target.value, unit: undefined } })}>
        {orgs.map((one) => (
          <option key={one.id} value={one.id}>{one.label}</option>
        ))}
      </select>
    </label>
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
  const chosen = org ?? me.orgs[0]?.id
  // An old address that names a unit and no org is the first org's.
  if (org === undefined && legacyUnit !== undefined && chosen !== undefined) return <Navigate to="/org/{-$org}/{-$unit}" params={{ org: chosen, unit: legacyUnit }} search={{ tab, ...(textOf(namedPerson) === undefined ? {} : { person: textOf(namedPerson) }) }} replace />
  return (
    <section className="units-page" aria-label={t.orgUnits.title}>
      <h1 className="sr-only">{t.orgUnits.title}</h1>
      {chosen === undefined ? null : <OrgSelect orgs={me.orgs} value={chosen} />}
      <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
        {chosen === undefined ? (
          <div className="empty">
            <strong>{t.orgUnits.empty.title}</strong>
            <p className="muted">{t.orgUnits.empty.text}</p>
          </div>
        ) : about.capabilities.includes('orgChart') ? (
          <UnitsOfOrg org={chosen} unit={unit} tab={tab} person={textOf(namedPerson)} assignee={textOf(namedAssignee)} asked={{ task: textOf(task), heldBy: textOf(heldBy), via: textOf(via) }} />
        ) : (
          <OldNode />
        )}
      </Region>
    </section>
  )
}
