import '@/i18n/areas/talk'
import { ApiError } from '@/api/errors'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { WriteBox, WriteSend } from '@/shared/ui/write-box'
import { ReadingShape } from './ReadingShape'
import { ChatNotThere, ReadFailed } from './states'

interface Props {
  label: string | undefined
  isInWindow: boolean
  /** Why the read failed; none while it is on its way. */
  error: Error | undefined
  onAgain: () => void
}

/**
 * A chat that is not read yet, or could not be: the head and the box stay where they will be, and the box is not written in. A chat the node says it has none of (404) has
 * neither: it is not there.
 */
export function Unread({ label, isInWindow, error, onAgain }: Props) {
  const { t } = useI18n()
  if (error instanceof ApiError && error.status === 403) return <ReadFailed error={error} onAgain={onAgain} />
  if (error instanceof ApiError && error.status === 404) return <ChatNotThere isInWindow={isInWindow} code={error.code} />
  return (
    <>
      {error === undefined ? <ReadingShape /> : <ReadFailed error={error} onAgain={onAgain} />}
      {label === undefined ? null : (
        // Out of the accessibility tree too, as an inert box is in a browser: the box to write in is the one that comes with the chat.
        <div className="talk-dock" inert aria-hidden="true">
          <WriteBox voice={error === undefined ? <IconButton icon="mic" disabled /> : null} send={error === undefined ? <WriteSend label={t.icons.words.send} disabled /> : null}>
            <span className="muted write-field">{t.talk.composer.field(label)}</span>
          </WriteBox>
        </div>
      )}
    </>
  )
}
