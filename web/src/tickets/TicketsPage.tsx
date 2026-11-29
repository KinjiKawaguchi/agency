import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery, ticketsQuery } from '../api/queries'
import type { OrgTicketsAnswer } from '../api/ticketsAnswers'
import { useI18n } from '../i18n'
import { Loading, Skeleton } from '../shared/Skeleton'
import { EpicCard } from './EpicCard'
import { epicsOf, grouped, looseOf, splitFinished } from './order'
import { TicketRow } from './TicketRow'
import { useTicketsAccess } from './useTicketsAccess'
import './tickets.css'
import '../i18n/areas/tickets'

interface PageProps {
  /** The org to show; the first the owner can read when absent or unknown. */
  org: string | undefined
  onChange: (org: string) => void
}

/** The owner's screen of all the work: every epic with its children and every ticket in no epic, by the priority the work is handed out in. */
export function TicketsPage({ org, onChange }: PageProps) {
  const { t } = useI18n()
  const api = useApi()
  const access = useTicketsAccess()
  const me = useQuery(meQuery(api))
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.tickets.unavailable}</p>
  const chosen = access.orgs.find((one) => one === org) ?? access.orgs[0]
  const labels = new Map((me.data?.orgs ?? [] /* stand-in-ok(routing): names for the orgs of the picker; an org with no name here is listed by its id */).map((one) => [one.id, one.label]))
  return (
    <>
      <h1 className="page-title">{t.tickets.title}</h1>
      <p className="muted tk-lead">{t.tickets.lead}</p>
      {chosen === undefined ? null : (
        <>
          {access.orgs.length > 1 ? (
            <label className="tk-org">
              <span className="muted">{t.tickets.org}</span>
              <select value={chosen} onChange={(event) => onChange(event.target.value)}>
                {access.orgs.map((one) => (
                  <option key={one} value={one}>{labels.get(one) ?? one}</option>
                ))}
              </select>
            </label>
          ) : null}
          <OrgTickets key={chosen} org={chosen} />
        </>
      )}
    </>
  )
}

function OrgTickets({ org }: { org: string }) {
  const { t } = useI18n()
  const api = useApi()
  const tickets = useQuery(ticketsQuery(api, org))
  if (tickets.data === undefined) {
    return tickets.error === null ? <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading> : <p className="empty" role="alert">{failureText(t, tickets.error)}</p>
  }
  return (
    <>
      <Missing answer={tickets.data} />
      <Work answer={tickets.data} />
      <p className="muted tk-source">{t.tickets.source(`/api/orgs/${encodeURIComponent(org)}/tickets`)}</p>
    </>
  )
}

/** The teams whose tickets are not here, first, so that a team that did not answer is never taken for one with nothing to do. */
function Missing({ answer }: { answer: OrgTicketsAnswer }) {
  const { t } = useI18n()
  if (answer.unavailable.length === 0) return null
  return (
    <div className="tk-missing" role="status">
      <p>{t.tickets.teamsMissing}</p>
      <ul>
        {answer.unavailable.map((one) => (
          <li key={one.team}>{t.tickets.missing(one.team, one.reason)}</li>
        ))}
      </ul>
    </div>
  )
}

function Work({ answer }: { answer: OrgTicketsAnswer }) {
  const { t } = useI18n()
  const { open, finished } = splitFinished(epicsOf(answer))
  const epics = grouped(open)
  const loose = grouped(looseOf(answer))
  if (epics.length === 0 && finished.length === 0 && loose.length === 0) return <p className="muted">{t.tickets.empty}</p>
  return (
    <>
      {epics.length === 0 && finished.length === 0 ? null : (
        <section className="tk-section" aria-label={t.tickets.epics}>
          <h2>{t.tickets.epics}</h2>
          {epics.map((group) => (
            <div key={group.priority} className="tk-group">
              <h3 className="tk-group-title">{t.tickets.priorities[group.priority]}</h3>
              {group.items.map(({ team, item }) => (
                <EpicCard key={`${team}/${item.ref}`} epic={item} scope={{ org: answer.org, team }} />
              ))}
            </div>
          ))}
          {finished.length === 0 ? null : (
            <details className="tk-group tk-finished">
              <summary className="tk-group-title">{t.tickets.finished(finished.length)}</summary>
              {finished.map(({ team, item }) => (
                <EpicCard key={`${team}/${item.ref}`} epic={item} scope={{ org: answer.org, team }} />
              ))}
            </details>
          )}
        </section>
      )}
      {loose.length === 0 ? null : (
        <section className="tk-section" aria-label={t.tickets.withoutEpic}>
          <h2>{t.tickets.withoutEpic}</h2>
          {loose.map((group) => (
            <div key={group.priority} className="tk-group">
              <h3 className="tk-group-title">{t.tickets.priorities[group.priority]}</h3>
              <ul className="card tk-children">
                {group.items.map(({ team, item }) => (
                  <TicketRow key={`${team}/${item.ref}`} ticket={item} scope={{ org: answer.org, team }} />
                ))}
              </ul>
            </div>
          ))}
        </section>
      )}
    </>
  )
}
