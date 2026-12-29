import '@/i18n/areas/openRequest'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { DraftMark } from '../decide/DraftMark'

interface CommentsButtonProps {
  count: number
  /** Whether a comment can be written, or the comments can only be read. */
  canComment: boolean
  isDrawn: boolean
  /** Whether a comment that was written waits to be sent: the button says it while the comments are closed. */
  hasDraft: boolean
  drawerId: string
  onPress: () => void
}

/** Opens the comments of the open request and closes them again: named by what can be done there, with how many there are. */
export function CommentsButton({ count, canComment, isDrawn, hasDraft, drawerId, onPress }: CommentsButtonProps) {
  const { t } = useI18n()
  const text = t.openRequest
  const waitsId = hasDraft && !isDrawn ? `${drawerId}-draft` : undefined
  return (
    <span className="request-comments">
      <IconButton icon="chat" className="request-icon" label={canComment ? text.addComment(count) : text.comments(count)} aria-pressed={isDrawn} aria-controls={drawerId} aria-describedby={waitsId} onClick={onPress} />
      {count === 0 ? null : (
        <span className="request-count" aria-hidden="true">
          {count}
        </span>
      )}
      {waitsId === undefined ? null : <DraftMark id={waitsId} />}
    </span>
  )
}
