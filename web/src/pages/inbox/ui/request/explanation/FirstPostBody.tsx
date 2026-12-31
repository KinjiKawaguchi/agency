import { Suspense, lazy } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { askAgain } from '@/shared/lib/loading'
import { Paragraphs } from './Paragraphs'
import { useRichRequests } from './useRichRequests'

/** The reading and drawing of an explanation is loaded when a request that has one is opened. */
const RichBody = lazy(() => askAgain(() => import('./RichBody')))

interface FirstPostBodyProps {
  request: TeamRequest
  /** Who wrote the request (the first post's author). */
  author: string
  /** The request's page is drawn in the open request's main area, so the first post leaves it out. */
  isPageApart?: boolean | undefined
}

/**
 * The body of the first post: the author's explanation where the node lists `richRequests` and the request has one with something to draw, and `context` (the same content, as
 * plain text) where it does not, and while the explanation is loaded. An explanation that the runtime replaces while the request is open is drawn as it now is (what the owner is told of the change, and what waits for them, is the
 * open request's).
 */
export function FirstPostBody({ request, author, isPageApart }: FirstPostBodyProps) {
  const isRich = useRichRequests(request.explanation !== undefined)
  const plain = request.context === '' ? null : <Paragraphs text={request.context} />
  if (!isRich || request.explanation === undefined) return plain
  return (
    <Suspense fallback={plain}>
      <RichBody request={request} author={author} isPageApart={isPageApart} />
    </Suspense>
  )
}
