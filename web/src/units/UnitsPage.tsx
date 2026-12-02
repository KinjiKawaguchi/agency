import { useSuspenseQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { meQuery, orgChartQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Region } from '../shared/Region'
import { Loading, Skeleton } from '../shared/Skeleton'
import { INDENT } from './unitModel'
import { UnitTree } from './UnitTree'
import { useAgentStates } from './useAgentStates'
import './units.css'
import '../i18n/areas/orgUnits'

interface Props {
  /** The org to draw; the account's first when none is named. */
  org: string | undefined
  /** The unit that is open. */
  unit: string | undefined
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

function UnitsOfOrg({ org, unit }: { org: string; unit: string | undefined }) {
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
  return (
    <>
      <p className="units-count">{t.orgUnits.count(chart.units.length, chart.members.length)}</p>
      <UnitTree org={org} chart={chart} agentStates={agentStates} selected={unit} onSelect={(next) => void navigate({ to: '/units', search: { org, unit: next } })} />
    </>
  )
}

/** The tree of units of an org, the left side of the org screen (the unit page is the right side, agency#1514). */
export function UnitsPage({ org, unit }: Props) {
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
          <UnitsOfOrg org={chosen} unit={unit} />
        )}
      </Region>
    </section>
  )
}
