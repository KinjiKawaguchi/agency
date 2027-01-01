import { useQueryClient } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { failureText } from '../api/failure'
import { TEAM_KEY } from '../api/queries'
import { useI18n } from '../i18n'
import { replicaCause, type ReplicaSource } from './replicaNotice'
import { useSaysHere } from './saidByPage'
import type { NoticeThing } from './ui/notice-list'
import '../i18n/areas/unreadTeams'
import './teamsUnread.css'

/** A team the screen cannot show as it is now: nothing of it was read (`error`), or what is shown is a copy whose refresh failed (`source`). */
export type TroubledTeam = { org: string; team: string; label: string } & ({ error: Error } | { source: ReplicaSource })

export interface TeamsSaid {
  title: string
  /** Each team by its name, with its reason and the time of what is shown of it. */
  things: readonly NoticeThing[]
  /** The same as one text: the one team's reason, or each team's under its name. */
  reasons: ReactNode
  readAgain: () => void
}

/** What is said of the teams that could not be read, of their requests or of their work, in one line for all of them; nothing while every team is read. */
export function useTeamsUnread(teams: readonly TroubledTeam[], about: 'requests' | 'work', isSeen = true): TeamsSaid | undefined {
  const { t, fmt } = useI18n()
  const queryClient = useQueryClient()
  useSaysHere('teams', isSeen && teams.length > 0)
  const [first] = teams
  if (first === undefined) return undefined
  const words = t.unreadTeams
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
  const things = teams.map((one) => ({ key: `${one.org}/${one.team}`, name: one.label, why: why(one) }))
  return {
    things,
    title: teams.length === 1 ? words[about].one(first.label) : words[about].many(teams.length),
    reasons: things.map((one) => (
      <span key={one.key} className="teams-unread-team">
        {things.length === 1 ? null : <b>{one.name}</b>}
        {one.why}
      </span>
    )),
    readAgain: () => {
      for (const one of teams) void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, one.org, one.team] })
    },
  }
}
