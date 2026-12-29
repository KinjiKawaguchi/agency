import { useI18n } from '@/i18n'
import { Skeleton } from '@/shared/Skeleton'
import '@/i18n/areas/talk'

const ROWS = [0, 1, 2, 3, 4]

/** The list while it is read: rows in their shape, a face and a bar. */
export function LoadingRows() {
  const { t } = useI18n()
  return (
    <div className="talk-loading" role="status" aria-busy="true">
      <span className="sr-only">{t.talk.head.loading}</span>
      {ROWS.map((row) => (
        <div key={row} className="talk-loading-row">
          <Skeleton kind="box" />
          <Skeleton />
        </div>
      ))}
    </div>
  )
}
