import { useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { OrgChart } from '../../api/clientApi'
import { useApi } from '../../api/context'
import { ticketsQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { Region } from '../../shared/Region'
import { Loading, Skeleton } from '../../shared/Skeleton'
import { shortTitle } from '../tabs/tasks/taskModel'
import { heldBy } from './heldBy'
import '../../i18n/areas/unitPerson'
import '../../i18n/areas/unitTasks'

interface Props {
  org: string
  chart: OrgChart
  /** The names the member has in the teams that name them (a team's key `org/team` to the runtime's name), or undefined while the teams are read or when none names them. */
  names: ReadonlyMap<string, string> | undefined
  /** Whether the owner's access to the tickets or the names are still being read: the tasks are not drawn, nor said to be none, until both are known. */
  isAwaited: boolean
}

/**
 * The tasks an agent holds: in progress, waiting for release and next, by project, and how many are in the backlog. The tickets are the owner's alone, so a viewer the node does
 * not give them to is shown no section at all (`useTasksAccess`), and a read that fails is the section's failure, with its retry. An agent no team names is not counted as holding none.
 */
export function HeldTasks({ org, chart, names, isAwaited }: Props) {
  const { t } = useI18n()
  return (
    <section className="person-held" aria-label={t.unitPerson.held.title}>
      {isAwaited ? (
        <Loading quiet>
          <Head count={undefined} isAwaited />
          <Skeleton kind="line" />
        </Loading>
      ) : names === undefined ? (
        <>
          <Head count={undefined} isAwaited={false} />
          <p className="muted">{t.unitPerson.held.unnamed}</p>
        </>
      ) : (
        <Region what={t.unitPerson.held.title} skeleton={<Head count={undefined} isAwaited />}>
          <HeldRead org={org} chart={chart} names={names} />
        </Region>
      )}
    </section>
  )
}

/** The heading with the number of tasks held: the words stay while the number is read, and only the number is a bar. */
function Head({ count, isAwaited }: { count: number | undefined; isAwaited: boolean }) {
  const { t, fmt } = useI18n()
  return (
    <div className="us-h">
      {t.unitPerson.held.title}
      {count !== undefined ? <span className="count"> {fmt.integer(count)}</span> : null}
      {isAwaited ? <Skeleton kind="short" /> : null}
    </div>
  )
}

function HeldRead({ org, chart, names }: { org: string; chart: OrgChart; names: ReadonlyMap<string, string> }) {
  const { t } = useI18n()
  const text = t.unitPerson.held
  const api = useApi()
  const { data } = useSuspenseQuery(ticketsQuery(api, org))
  const held = heldBy(data, names)
  const unread = held.unread.map((team) => chart.units.find((unit) => unit.id === team)?.label ?? team)
  const count = held.groups.reduce((sum, group) => sum + group.tasks.length, 0)
  return (
    <>
      <Head count={count} isAwaited={false} />
      {held.groups.length === 0 && unread.length === 0 ? <p className="muted">{text.empty}</p> : null}
      {held.groups.map((group) => (
        <div key={group.project === undefined ? 'no-project' : group.project.key} className="person-held-group">
          <h4>{group.project === undefined ? text.noProject : group.project.title}</h4>
          <ul>
            {group.tasks.map(({ key, ticket }) => (
              <li key={key}>
                <span>{shortTitle(ticket.title)}</span>
                <span className="muted">{t.unitTasks.states[ticket.status]}</span>
              </li>
            ))}
          </ul>
        </div>
      ))}
      {held.backlog.map(({ team, name, count: backlogCount }) => {
        const backlog = text.backlog(backlogCount, chart.units.find((unit) => unit.id === team)?.label ?? team)
        return (
          <p key={team} className="muted">
            <Link className="person-held-link" to="/units/{-$unit}" params={{ unit: team }} search={{ org, tab: 'tasks', assignee: name }}>
              {backlog.link}
            </Link>
            {backlog.rest}
          </p>
        )
      })}
      {unread.length === 0 ? null : <p className="muted">{text.unread(unread)}</p>}
    </>
  )
}
