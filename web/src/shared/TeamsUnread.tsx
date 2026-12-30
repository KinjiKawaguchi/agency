import { useQueryClient } from '@tanstack/react-query'
import { failureText } from '../api/failure'
import { TEAM_KEY } from '../api/queries'
import { useI18n } from '../i18n'
import { replicaCause, type ReplicaSource } from './replicaNotice'
import { useSaysHere } from './saidByPage'
import { Trouble } from './ui/trouble'
import { DeferredFramedNotice } from './ui/deferred-framed-notice'
import { PlainButton } from './ui/plain-button'
import '../i18n/areas/unreadTeams'
import './teamsUnread.css'

/** A team the screen cannot show as it is now: nothing of it was read (`error`), or what is shown is a copy whose refresh failed (`source`). */
export type TroubledTeam = { org: string; team: string; label: string } & ({ error: Error } | { source: ReplicaSource })

interface Props {
  teams: readonly TroubledTeam[]
  /** What of them the screen holds: their requests, or their work. */
  about: 'requests' | 'work'
  /** Whether the line can be seen: one in a list that is off the screen says nothing for the page. */
  isSeen?: boolean
}

/**
 * One line, whatever the number of teams that could not be read: whose, and one button that reads them all again. Each team's reason, and the time of what is shown of it, stand behind
 * the mark. Nothing while every team is read.
 */
export function TeamsUnread({ teams, about, isSeen = true }: Props) {
  const { t, fmt } = useI18n()
  const queryClient = useQueryClient()
  useSaysHere('teams', isSeen && teams.length > 0)
  const [first] = teams
  if (first === undefined) return null
  const words = t.unreadTeams
  const readAgain = (): void => {
    for (const one of teams) void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, one.org, one.team] })
  }
  const why = (one: TroubledTeam) => {
    if ('error' in one) return <span>{failureText(t, one.error)}</span>
    const { fetchedAt } = one.source
    return (
      <>
        <span>{replicaCause(t, one.source)}</span>
        <span>{fetchedAt === undefined ? words.never : words.since(fmt.dateTime(fetchedAt))}</span>
      </>
    )
  }
  const title = teams.length === 1 ? words[about].one(first.label) : words[about].many(teams.length)
  const reasons = teams.map((one) => (
    <span key={`${one.org}/${one.team}`} className="teams-unread-team">
      {teams.length === 1 ? null : <b>{one.label}</b>}
      {why(one)}
    </span>
  ))
  if (about === 'requests') {
    return <DeferredFramedNotice className="teams-unread" title={title} reason={reasons} actions={<PlainButton look="outline" onClick={readAgain}>{words.readAgain}</PlainButton>} />
  }
  return (
    <Trouble
      className="teams-unread"
      what={title}
      label={words.about}
      act={{ word: words.readAgain, press: readAgain }}
    >
      {reasons}
      {teams.some((one) => 'error' in one) ? <span className="teams-unread-team">{words.workMissing}</span> : null}
    </Trouble>
  )
}
