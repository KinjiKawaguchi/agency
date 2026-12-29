import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainButton } from '@/shared/ui/plain-button'
import type { NodeSearch } from '../model/useNodeSearch'
import './conversationList.css'
import '@/i18n/areas/talk'

/** What the search says: that it is searching (to a screen reader alone), or that it could not, with the way to search again. The rows are then those from before. */
export function SearchLine({ search }: { search: NodeSearch }) {
  const { t } = useI18n()
  return (
    <>
      {search.status === 'searching' ? (
        <p className="sr-only" role="status">
          {t.talk.head.searching}
        </p>
      ) : null}
      {search.status === 'failed' ? (
        <div className="talk-trouble" role="alert">
          <AlertMark />
          <b>{t.talk.head.searchNotRun}</b>
          <PlainButton look="outline" onClick={search.retry}>
            {t.talk.head.searchRetry}
          </PlainButton>
        </div>
      ) : null}
    </>
  )
}
