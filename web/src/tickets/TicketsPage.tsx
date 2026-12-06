// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useMemo, useState, type ReactNode } from 'react'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery, ticketsQuery } from '../api/queries'
import type { OrgTicketsAnswer, ShownTicket } from '../api/ticketsAnswers'
import { useI18n } from '../i18n'
import { printable } from '../shared/printable'
import { Loading, Skeleton } from '../shared/Skeleton'
import { EpicCard } from './EpicCard'
import { epicsOf, grouped, looseOf, MOST_OPEN_SHOWN, splitDone, splitFinished, type Grouped, type Placed } from '../units/tabs/tasks/order'
import { TicketRow } from './TicketRow'
import { useTicketsAccess, type TicketsAccess } from '../units/tabs/tasks/useTicketsAccess'
import './tickets.css'
import '../i18n/areas/tickets'

interface PageProps {
  /** The org to show; prefer one that answered when absent. Refused orgs stay quiet; failures belong to the selected org. */
  org: string | undefined
  onChange: (org: string) => void
}

/** The owner's screen of all the work: every epic with its children and every ticket in no epic, by the priority the work is handed out in. */
export function TicketsPage({ org, onChange }: PageProps) {
  const { t } = useI18n()
  const api = useApi()
  const access = useTicketsAccess()
  const me = useQuery(meQuery(api))
  if (access.byOrg.size === 0) {
    if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
    if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
    return <p className="empty">{t.tickets.unavailable}</p>
  }
  const labels = new Map((me.data?.orgs ?? [] /* stand-in-ok(routing): names for orgs in the picker; use the id if a label is absent */).map((one) => [one.id, one.label]))
  return <TicketsOrgs org={org} onChange={onChange} access={access} labels={labels} />
}

function TicketsOrgs({ org, onChange, access, labels }: PageProps & { access: TicketsAccess; labels: ReadonlyMap<string, string> }) {
  const { t } = useI18n()
  const shown = [...access.byOrg].filter(([, one]) => one.status !== 'none').map(([id]) => id)
  const chosen = shown.find((one) => one === org) ?? shown.find((one) => access.byOrg.get(one)?.status === 'available') ?? shown[0]
  if (chosen === undefined) return null
  const selected = access.byOrg.get(chosen)!
  return (
    <>
      <h1 className="page-title">{t.tickets.title}</h1>
      <p className="muted tk-lead">{t.tickets.lead}</p>
      {org === undefined || chosen === org || access.byOrg.get(org)?.status === 'none' ? null : (
        <p className="muted tk-unheld" role="status">{t.tickets.orgNotShown(printable(org), labels.get(chosen) ?? chosen)}</p>
      )}
      {shown.length > 1 ? (
        <label className="tk-org">
          <span className="muted">{t.tickets.org}</span>
          <select value={chosen} onChange={(event) => onChange(event.target.value)}>
            {shown.map((one) => (
              <option key={one} value={one}>{labels.get(one) ?? one}</option>
            ))}
          </select>
        </label>
      ) : null}
      <section aria-label={labels.get(chosen) ?? chosen}>
        <h2>{labels.get(chosen) ?? chosen}</h2>
        {selected.status === 'unknown' ? <p className="empty" role="alert">{failureText(t, selected.error)}</p>
          : selected.status === 'loading' ? <Loading><Skeleton kind="short" /></Loading>
          : <OrgTickets key={chosen} org={chosen} />}
      </section>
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
          <li key={one.team}>{t.tickets.missing(one.team)}</li>
        ))}
      </ul>
    </div>
  )
}

function Work({ answer }: { answer: OrgTicketsAnswer }) {
  const { t } = useI18n()
  // Grouped once per answer, not on every render: an org can have thousands of tickets.
  const { epics, finished, loose } = useMemo(() => {
    const split = splitFinished(epicsOf(answer))
    return { epics: grouped(split.open), finished: split.finished, loose: grouped(looseOf(answer)) }
  }, [answer])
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
            <LooseGroup key={group.priority} group={group} org={answer.org} />
          ))}
        </section>
      )}
    </>
  )
}

/**
 * A priority group of the tickets in no epic: the open ones as they are, then the done ones folded under their count. A group with more open
 * ones than `MOST_OPEN_SHOWN` folds those under their count too, so no group draws thousands of rows.
 */
function LooseGroup({ group, org }: { group: Grouped<ShownTicket>; org: string }) {
  const { t, fmt } = useI18n()
  const { open, done } = useMemo(() => splitDone(group.items), [group.items])
  return (
    <div className="tk-group">
      <h3 className="tk-group-title">{t.tickets.priorities[group.priority]}</h3>
      {open.length === 0 ? null : open.length > MOST_OPEN_SHOWN ? (
        <Fold className="tk-fold" title={t.tickets.openTickets(fmt.integer(open.length))}>{() => <Rows items={open} org={org} />}</Fold>
      ) : (
        <Rows items={open} org={org} />
      )}
      {done.length === 0 ? null : <Fold className="tk-fold" title={t.tickets.doneTickets(fmt.integer(done.length))}>{() => <Rows items={done} org={org} />}</Fold>}
    </div>
  )
}

function Rows({ items, org }: { items: ReadonlyArray<Placed<ShownTicket>>; org: string }) {
  return (
    <ul className="card tk-children">
      {items.map(({ team, item }) => (
        <TicketRow key={`${team}/${item.ref}`} ticket={item} scope={{ org, team }} />
      ))}
    </ul>
  )
}

/** A fold, closed at first, that draws what it holds only while it is open: thousands of folded rows cost nothing until the owner asks for them. */
function Fold({ title, className, children }: { title: string; className: string; children: () => ReactNode }) {
  const [isOpen, setIsOpen] = useState(false)
  return (
    <details className={className} open={isOpen}>
      <summary
        onClick={(event) => {
          event.preventDefault()
          setIsOpen((was) => !was)
        }}
      >
        {title}
      </summary>
      {isOpen ? children() : null}
    </details>
  )
}
