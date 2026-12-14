import type { TeamRequest } from '../../../api/teamview'
import { modelOf } from '../explanation/model'
import { PageFrame } from '../page/PageFrame'
import type { PageBinding } from './usePageLinks'
import '../explanation/explanation.css'

interface PageMainProps {
  request: TeamRequest
  author: string
  binding: PageBinding
}

/** The request's page in the open request's main area, joined to its header. It is loaded with the page: a request without one never loads it. */
export default function PageMain({ request, author, binding }: PageMainProps) {
  const page = modelOf(request.explanation)?.page
  if (page === undefined) return null
  return <PageFrame author={author} html={page.html} fallback={page.fallback} binding={binding} isMain />
}
