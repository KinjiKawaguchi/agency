import { useSuspenseQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { meQuery, orgChartQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Region } from '../shared/Region'
import { Loading, Skeleton } from '../shared/Skeleton'
import { INDENT } from './unitModel'
import { PersonPage } from './person/PersonPage'
import { UnitPage } from './UnitPage'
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
  /** The assignee the address narrows the tasks to (`?assignee=`), if any. */
  assignee?: unknown
  /** The member whose page is open, if the address names one. */
  person?: unknown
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

function UnitsOfOrg({ org, unit, tab, person, assignee }: { org: string; unit: string | undefined; tab: UnitTab; person: string | undefined; assignee: string | undefined }) {
  const { t } = useI18n()
  const api = useApi()
  const navigate = useNavigate()
  const { data: chart } = useSuspenseQuery(orgChartQuery(api, org))
  const agentStates = useAgentStates(org)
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
        <UnitTree org={org} chart={chart} agentStates={agentStates} selected={unit} openedPerson={person} onSelect={(next) => void navigate({ to: '/units/{-$unit}', params: { unit: next }, search: { org, tab } })} onOpenPerson={(member, from) => void navigate({ to: '/units/{-$unit}', params: { unit: from }, search: { org, tab, person: member } })} />
      </div>
      <div className="units-detail">
        {person !== undefined ? <PersonPage org={org} chart={chart} unit={unit} member={person} /> : unit === undefined ? <p className="muted units-choose">{t.orgUnits.page.choose}</p> : <UnitPage org={org} chart={chart} unit={unit} tab={tab} assignee={assignee} />}
      </div>
    </div>
  )
}

/** The tree of units of an org, the left side of the org screen (the unit page is the right side, agency#1514). */
export function UnitsPage({ org: named, unit, tab: namedTab, person: namedPerson, assignee: namedAssignee }: Props) {
  const org = textOf(named)
  const tab = tabOf(namedTab)
  const { t } = useI18n()
  const api = useApi()
  const { data: me } = useSuspenseQuery(meQuery(api))
  const chosen = org ?? me.orgs[0]?.id
  return (
    <section className="units-page" aria-label={t.orgUnits.title}>
      <h1 className="sr-only">{t.orgUnits.title}</h1>
      <Region what={t.orgUnits.what} skeleton={<UnitsSkeleton />}>
        {chosen === undefined ? (
          <div className="empty">
            <strong>{t.orgUnits.empty.title}</strong>
            <p className="muted">{t.orgUnits.empty.text}</p>
          </div>
        ) : (
          <UnitsOfOrg org={chosen} unit={unit} tab={tab} person={textOf(namedPerson)} assignee={textOf(namedAssignee)} />
        )}
      </Region>
    </section>
  )
}
