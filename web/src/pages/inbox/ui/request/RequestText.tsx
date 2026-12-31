import { useRef, type ReactNode } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { ChosenWords } from './ChosenWords'
import { FirstPost } from './FirstPost'

interface RequestTextProps {
  /** The id of the text, by which a comment finds the words it quotes. */
  id: string
  request: TeamRequest
  author: string
  /** The whole title, where the head cuts it. */
  title: ReactNode
  /** Comments on words chosen in the text; none where no comment can be written. */
  onComment: ((words: string) => void) | undefined
}

/** What the author wrote, as it is read: a request with no page of its own. */
export function RequestText({ id, request, author, title, onComment }: RequestTextProps) {
  const body = useRef<HTMLDivElement>(null)
  return (
    <div className="request-scroll pane-scroll">
      {title}
      <div className="request-body" id={id} ref={body}>
        <FirstPost request={request} author={author} />
        {onComment === undefined ? null : <ChosenWords body={body} onComment={onComment} />}
      </div>
    </div>
  )
}
