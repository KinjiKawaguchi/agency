import type { TeamRequest } from '../../../api/teamview'
import { ExplanationView } from './ExplanationView'
import { modelOf } from './model'
import './explanation.css'

interface RichBodyProps {
  request: TeamRequest
  author: string
  isChanged: boolean
  onReadChange: () => void
}

/**
 * The explanation of a request as it is drawn, or `context` when nothing of the explanation is left to draw. It is loaded when a request that has an explanation is opened, so that the
 * script every page loads does not carry the parts, their styles and the reading of them.
 */
export default function RichBody({ request, author, isChanged, onReadChange }: RichBodyProps) {
  const model = modelOf(request.explanation)
  if (model === undefined) return request.context === '' ? null : <p className="inbox-post-text">{request.context}</p>
  return <ExplanationView model={model} author={author} isChanged={isChanged} onReadChange={onReadChange} />
}
