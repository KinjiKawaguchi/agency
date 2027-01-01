import { useI18n } from '../i18n'
import '../i18n/areas/unreadTeams'
import { Trouble } from './ui/trouble'
import { useTeamsUnread, type TroubledTeam } from './useTeamsUnread'

/** One line, whatever the number of teams whose work could not be read: whose, and one button that reads them all again. Why stands behind the mark. Nothing while every team is read. */
export function WorkUnread({ teams }: { teams: readonly TroubledTeam[] }) {
  const words = useI18n().t.unreadTeams
  const said = useTeamsUnread(teams, 'work')
  if (said === undefined) return null
  return (
    <Trouble className="teams-unread" what={said.title} label={words.about} act={{ word: words.readAgain, press: said.readAgain }}>
      {said.reasons}
      {teams.some((one) => 'error' in one) ? <span className="teams-unread-team">{words.workMissing}</span> : null}
    </Trouble>
  )
}
