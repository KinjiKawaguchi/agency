import '@/i18n/areas/inboxPage'
import '@/i18n/areas/openRequest'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import './commentsMissing.css'

/** What stands in the place of the comments while their files did not come: why, the way to ask again, and the way to close them. */
export function CommentsMissing({ id, onClose, children }: { id: string; onClose: () => void; children: ReactNode }) {
  const { t } = useI18n()
  const text = t.inboxPage
  return (
    <aside id={id} className="comments-missing" aria-label={t.openRequest.comments(0)}>
      <IconButton icon="close" className="request-icon is-quiet" label={text.bar.close} onClick={onClose} />
      {children}
    </aside>
  )
}
