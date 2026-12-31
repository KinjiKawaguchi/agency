import { useI18n } from '@/i18n'
import { Loading, Skeleton } from '@/shared/Skeleton'
import '@/i18n/areas/talk'

/** Where the entries will be: bars in the shape of messages, said in words to a screen reader alone. */
export function ReadingShape() {
  const { t } = useI18n()
  return (
    <div className="talk-shape">
      <Loading>
        <span className="sr-only">{t.talk.reading}</span>
        <div className="talk-shape-lines">
          <Skeleton />
          <Skeleton />
          <Skeleton />
          <Skeleton />
          <Skeleton />
        </div>
      </Loading>
    </div>
  )
}
