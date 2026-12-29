import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { ApiError } from '@/api/errors'
import { Composer } from './Composer'
import { ConversationHead } from './ConversationHead'
import { ReadingShape } from './ReadingShape'
import { LaterState } from './states/LaterState'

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
  const agent = participantEntry(useTalkableAgents(), org, team, talkWith)
  if (error instanceof ApiError && error.status === 404) return <LaterState>{({ NotThere }) => <NotThere isInWindow={isInWindow} />}</LaterState>
  return (
    <div className="talk-chat">
      {isInWindow || agent === undefined ? null : <ConversationHead conversation={agent} org={org} team={team} way={way} />}
      {error === undefined ? <ReadingShape /> : <LaterState>{({ ReadFailed }) => <ReadFailed error={error} onAgain={onAgain} />}</LaterState>}
      {agent === undefined ? null : (
        <div className="talk-dock" inert>
          <Composer org={org} team={team} talkWith={talkWith} label={agent.label} />
        </div>
      )}
    </div>
  )
}
