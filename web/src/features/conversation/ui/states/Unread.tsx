import '@/i18n/areas/talk'
import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { ApiError } from '@/api/errors'
import { useI18n } from '@/i18n'
import { ConversationHead } from '../ConversationHead'
import { ReadingShape } from './ReadingShape'
import { NotThere, ReadFailed } from './states'

interface Props {
  org: string
  team: string
  talkWith: string
  isInWindow: boolean
  way?: readonly string[] | undefined
  /** Why the read failed; none while it is on its way. */
  error: Error | undefined
  onAgain: () => void
}

/**
 * A chat that is not read yet, or could not be: the head and the box stay where they will be, and the box is not written in. A chat the node says it has none of (404) has
 * neither: it is not there.
 */
export function Unread({ org, team, talkWith, isInWindow, way, error, onAgain }: Props) {
  const { t } = useI18n()
  const agent = participantEntry(useTalkableAgents(), org, team, talkWith)
  if (error instanceof ApiError && error.status === 403) return <ReadFailed error={error} onAgain={onAgain} />
  if (error instanceof ApiError && error.status === 404) return <NotThere isInWindow={isInWindow} code={error.code} />
  return (
    <div className="talk-chat">
      {isInWindow || agent === undefined ? null : <ConversationHead conversation={agent} org={org} team={team} way={way} />}
      {error === undefined ? <ReadingShape /> : <ReadFailed error={error} onAgain={onAgain} />}
      {agent === undefined ? null : (
        // Out of the accessibility tree too, as an inert box is in a browser: the box to write in is the one that comes with the chat.
        <div className="talk-dock" inert aria-hidden="true">
          <div className="talk-composer-row"><span className="muted talk-field">{t.talk.composer.field(agent.label)}</span></div>
        </div>
      )}
    </div>
  )
}
