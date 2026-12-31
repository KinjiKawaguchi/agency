import type { TeamRequest } from '@/api/teamview'
import { ExplanationView, modelOf } from '@/entities/explanation'
import { Paragraphs } from './Paragraphs'

interface RichBodyProps {
  request: TeamRequest
  author: string
  isPageApart?: boolean | undefined
}

/**
 * The explanation of a request as it is drawn, or `context` when nothing of the explanation is left to draw. It is loaded when a request that has an explanation is opened, so that the
 * script every page loads does not carry the parts, their styles and the reading of them.
 */
export default function RichBody({ request, author, isPageApart }: RichBodyProps) {
  const model = modelOf(request.explanation)
  if (model === undefined) return request.context === '' ? null : <Paragraphs text={request.context} />
  return <ExplanationView model={model} author={author} isPageApart={isPageApart} />
}
