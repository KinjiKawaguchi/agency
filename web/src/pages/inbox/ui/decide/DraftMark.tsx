import '@/i18n/areas/openRequest'
import { useI18n } from '@/i18n'
import './draftMark.css'

/** On a button of the head whose place is closed and holds a draft: a dot, and its words, which are the button's description (`aria-describedby` with this `id`). */
export function DraftMark({ id }: { id: string }) {
  const { t } = useI18n()
  return (
    <span className="draft-mark">
      <span id={id} className="sr-only">
        {t.openRequest.draftWaits}
      </span>
    </span>
  )
}
