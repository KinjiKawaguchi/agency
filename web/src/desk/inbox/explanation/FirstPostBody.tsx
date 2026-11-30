import { Suspense, lazy, useState } from 'react'
import type { TeamRequest } from '../../../api/teamview'
import { explanationKey } from './explanationKey'
import { useRichRequests } from './useRichRequests'

/** The reading and drawing of an explanation is loaded when a request that has one is opened. */
const RichBody = lazy(() => import('./RichBody'))

interface FirstPostBodyProps {
  request: TeamRequest
  /** Who wrote the request (the first post's author). */
  author: string
}

/**
 * The body of the first post: the author's explanation where the node lists `richRequests` and the request has one with something to draw, and `context` (the same content, as
 * plain text) where it does not, and while the explanation is loaded. An explanation that the runtime replaces while the request is open is drawn as it now is, and the viewer is
 * told that it changed.
 */
export function FirstPostBody({ request, author }: FirstPostBodyProps) {
  const isRich = useRichRequests(request.explanation !== undefined)
  const key = explanationKey(request.explanation)
  // What the viewer has read of it: the explanation as it was when the request was opened (the open request is a component of its own for each request).
  const [readKey, setReadKey] = useState(key)
  const plain = request.context === '' ? null : <p className="inbox-post-text">{request.context}</p>
  if (!isRich || request.explanation === undefined) return plain
  return (
    <Suspense fallback={plain}>
      <RichBody request={request} author={author} isChanged={key !== readKey} onReadChange={() => setReadKey(key)} />
    </Suspense>
  )
}
