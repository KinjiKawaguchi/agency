import { useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { ticketsQuery } from '@/api/lazyQueries/tickets'
import { useI18n } from '@/i18n'
import { Nothing, PartHead } from '@/shared/Part'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { StateIcon } from '../tabs/tasks/icons'
import { shortTitle } from '../tabs/tasks/taskModel'
import type { AgentNames } from './agentNames'
import { heldBy } from './heldBy'
import './person.css'
import '@/i18n/areas/unitPerson'
import '@/i18n/areas/unitTasks'

interface Props {
  org: string
  chart: OrgChart
  /** How the teams of the org name the member: the tasks are not drawn, nor said to be none, until every team has answered. */
  identity: AgentNames
  /** What the member is: the sentence that says no team names them calls them by it. */
  kind: 'person' | 'agent'
  /** Whose page it is, and the unit that page was opened from: a task opens with the way back to them. */
  member: string
  via: string | undefined
  /** Whether the owner's access to the tickets is still being read. */
  isAccessAwaited: boolean
}

/**
 * The tasks an agent holds: in progress, waiting for release and next, by project, and how many are in the backlog. The tickets are the owner's alone, so a viewer the node does
 * not give them to is shown no section at all (`useTasksAccess`), and a read that fails is the section's failure, with its retry. An agent no team names is not counted as holding none.
 */
export function HeldTasks({ org, chart, kind, member, via, identity, isAccessAwaited }: Props) {
  const { t } = useI18n()
  const text = t.unitPerson.held
  return (
    <section className="part person-held" aria-label={text.title}>
      {isAccessAwaited || identity.status === 'loading' ? (
        <Loading quiet>
          <Head count={undefined} isAwaited />
          <Skeleton kind="line" />
        </Loading>
      ) : identity.names.size === 0 ? (
        <>
          <Head count={undefined} isAwaited={false} />
          <Nothing icon="tasks">{identity.unread.length === 0 ? (kind === 'agent' ? text.unnamed : text.unnamedMember) : text.unread(identity.unread)}</Nothing>
        </>
      ) : (
        <Region what={text.title} skeleton={<Head count={undefined} isAwaited />}>
          <HeldRead org={org} chart={chart} member={member} via={via} names={identity.names} unreadViews={identity.unread} />
        </Region>
      )}
    </section>
  )
}

/** The heading with the number of tasks held: the words stay while the number is read, and only the number is a bar. */
function Head({ count, isAwaited }: { count: number | undefined; isAwaited: boolean }) {
  const { t, fmt } = useI18n()
  return (
    <PartHead
      title={t.unitPerson.held.title}
      icon="tasks"
      beside={
        <>
          {count !== undefined ? <span className="count">{fmt.integer(count)}</span> : null}
          {isAwaited ? <Skeleton kind="short" /> : null}
        </>
      }
    />
  )
}

function HeldRead({ org, chart, member, via, names, unreadViews }: { org: string; chart: OrgChart; member: string; via: string | undefined; names: ReadonlyMap<string, string>; unreadViews: readonly string[] }) {
  const { t } = useI18n()
  const text = t.unitPerson.held
  const api = useApi()
  const { data } = useSuspenseQuery(ticketsQuery(api, org))
  const held = heldBy(data, names)
  // A team the tickets lack and a team whose view could not be read are both ones whose tasks of the member are not known; each is named once.
  const unread = [...new Set([...held.unread.map((team) => chart.units.find((unit) => unit.id === team)?.label ?? team), ...unreadViews])]
  const count = held.groups.reduce((sum, group) => sum + group.tasks.length, 0)
  return (
    <>
      {/* With a team unread the number would count only the others and read as the whole. */}
      <Head count={unread.length === 0 ? count : undefined} isAwaited={false} />
      {held.groups.length === 0 && unread.length === 0 ? <Nothing icon="tasks">{text.empty}</Nothing> : null}
      {held.groups.map((group) => (
        <div key={group.project === undefined ? 'no-project' : group.project.key} className="person-held-group">
          <h4>{group.project === undefined ? text.noProject : group.project.title}</h4>
          <ul className="person-rows">
            {group.tasks.map(({ key, team, ticket }) => (
              <li key={key} className="person-row">
                <StateIcon state={ticket.status} decorative />
                <Link className="person-held-task" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }} search={{ tab: 'tasks', task: key, heldBy: member, ...(via === undefined ? {} : { via }) }}>
                  {shortTitle(ticket.title)}
                </Link>
                <span className="muted">{t.unitTasks.states[ticket.status]}</span>
              </li>
            ))}
          </ul>
        </div>
      ))}
      {held.backlog.map(({ team, name, count: backlogCount }) => {
        return (
          <p key={team} className="muted">
            <Link className="person-link" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }} search={{ tab: 'tasks', assignee: name }}>
              {text.backlog(backlogCount, chart.units.find((unit) => unit.id === team)?.label ?? team)}
            </Link>
          </p>
        )
      })}
      {unread.length === 0 ? null : <p className="muted">{text.unread(unread)}</p>}
    </>
  )
}
