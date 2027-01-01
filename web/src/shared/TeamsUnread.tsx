import { useI18n } from '../i18n'
import '../i18n/areas/unreadTeams'
import { DeferredFramedNotice } from './ui/deferred-framed-notice'
import { PlainButton } from './ui/plain-button'
import { useTeamsUnread, type TroubledTeam } from './useTeamsUnread'

interface Props {
  teams: readonly TroubledTeam[]
  /** Whether the line can be seen: one in a list that is off the screen says nothing for the page. */
  isSeen?: boolean
}

/** One notice, whatever the number of teams whose requests could not be read: whose, why, and one button that reads them all again. Nothing while every team is read. */
export function TeamsUnread({ teams, isSeen }: Props) {
  const { t } = useI18n()
  const said = useTeamsUnread(teams, 'requests', isSeen)
  if (said === undefined) return null
  return <DeferredFramedNotice className="teams-unread" title={said.title} reason={said.reasons} actions={<PlainButton look="outline" onClick={said.readAgain}>{t.unreadTeams.readAgain}</PlainButton>} />
}
