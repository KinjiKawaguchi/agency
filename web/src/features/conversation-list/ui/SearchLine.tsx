import { failureText } from '@/api/failure'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import type { NodeSearch } from '../model/useNodeSearch'
import './conversationList.css'
import '@/i18n/areas/talk'

/** What the search says under the head: that it is searching, or why it could not, and that the rows below are from before. Its line is kept while words are typed, so the rows do not move when it speaks. */
export function SearchLine({ search }: { search: NodeSearch }) {
  const { t } = useI18n()
  return (
    <div className="talk-search-line">
      {search.status === 'searching' ? (
        <p className="muted talk-searching" role="status">
          {t.talk.head.searching}
        </p>
      ) : null}
      {search.status === 'failed' ? (
        <p className="talk-search-failed" role="alert">
          {t.talk.head.searchFailed(failureText(t, search.error))} {t.talk.head.searchBefore}{' '}
          <PlainButton look="outline" onClick={search.retry}>
            {t.talk.head.searchAgain}
          </PlainButton>
        </p>
      ) : null}
    </div>
  )
}
