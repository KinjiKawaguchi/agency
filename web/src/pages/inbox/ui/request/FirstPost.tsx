import { lazy, Suspense } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { useI18n } from '@/i18n'
import { FirstPostBody } from './explanation/FirstPostBody'
import { askAgain } from '@/shared/lib/loading'

/** The Markdown renderer is large and only needed once a document body is opened. */
const Markdown = lazy(() => askAgain(() => import('@/shared/ui/Markdown')).then((module) => ({ default: module.Markdown })))

/** What the author wrote to be read before deciding: the explanation, and the document that came with it. */
export function FirstPost({ request, author, isPageApart }: { request: TeamRequest; author: string; isPageApart?: boolean | undefined }) {
  const { t, fmt } = useI18n()
  return (
    <>
      <FirstPostBody request={request} author={author} isPageApart={isPageApart} />
      {request.document === undefined ? null : (
        <details className="doc-body">
          <summary>{t.desk.inbox.thread.readDocument(fmt.integer(request.document.length))}</summary>
          <Suspense fallback={<p className="muted">{t.app.loading}</p>}>
            <Markdown source={request.document} />
          </Suspense>
        </details>
      )}
    </>
  )
}
