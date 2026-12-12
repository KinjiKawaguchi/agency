import type { NodeConvergenceEntry, TeamConvergence } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { knownReasonCode } from '../../shared/reasonCode'
import '../../i18n/areas/convergence'

type ReadNode = Extract<NodeConvergenceEntry, { state: 'read' }>
type ShownTeam = Exclude<TeamConvergence, { state: 'unknown' }>

/** A team's state as the node gave it; one the web does not know (a newer node's) is not shown (docs/protocol.md, "Convergence"). */
const isShown = (team: TeamConvergence): team is ShownTeam => team.state !== 'unknown'

function TeamLine({ team }: { team: ShownTeam }) {
  const { t } = useI18n()
  const words = t.convergence.team
  const state = team.state === 'running' ? (team.applied === undefined ? words.notSaid : words.applied(team.applied)) : words[team.state]
  return (
    <li className="cv-team" data-state={team.state}>
      <span className="cv-team-id">{team.team}</span> <span className="muted">{state}</span>
    </li>
  )
}

/** What a node that answered holds: its version against the newest, when it took it, whether it is late, and its teams. */
function ReadBody({ entry, newest }: { entry: ReadNode; newest: number }) {
  const { t, fmt } = useI18n()
  const words = t.convergence
  const teams = entry.teams.filter(isShown)
  return (
    <>
      <p className="cv-version">
        {entry.version === newest ? words.upToDate(entry.version) : words.behind(entry.version, newest)}
        {entry.tookAt === undefined ? null : <span className="muted"> · {words.tookAt(fmt.relative(entry.tookAt, t.time.justNow))}</span>}
      </p>
      {entry.isLate ? <p className="cv-late">{words.late}</p> : null}
      {teams.length === 0 ? null : (
        <ul className="cv-teams">
          {teams.map((team) => (
            <TeamLine key={team.team} team={team} />
          ))}
        </ul>
      )}
    </>
  )
}

/** Why a node could not be read: the web's own words for a code it knows, and the node's sentence for one it does not. */
function UnreachableBody({ reason, code }: { reason: string; code: string }) {
  const { t } = useI18n()
  const known = knownReasonCode(code)
  return <p className="cv-reason">{known === undefined ? reason : t.convergence.reasons[known]}</p>
}

/** One node of the org: its label (the home node marked as this node), its origin, and what it holds or why that is not known. A late node is drawn in red. */
export function NodeRow({ entry, newest }: { entry: NodeConvergenceEntry; newest: number }) {
  const { t } = useI18n()
  const isLate = entry.state === 'read' && entry.isLate
  return (
    <li className={isLate ? 'cv-node is-late' : 'cv-node'} data-state={entry.state}>
      <p className="cv-node-head">
        <b>{entry.node.label}</b>
        {entry.isHome ? <span className="muted"> ({t.convergence.thisNode})</span> : null}
        <span className="muted cv-origin"> {entry.node.origin}</span>
      </p>
      {entry.state === 'read' ? <ReadBody entry={entry} newest={newest} /> : entry.state === 'unreachable' ? <UnreachableBody reason={entry.reason} code={entry.code} /> : <p className="muted cv-reason">{t.convergence.notOffered(entry.release)}</p>}
    </li>
  )
}
