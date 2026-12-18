import '../../../i18n/areas/pagePlaces'
import type { ReactNode } from 'react'
import { useI18n } from '../../../i18n'
import { IconButton } from '../../../icons/IconButton'
import type { DeskItem } from '../../items'
import { ExplanationChanged } from '../explanation/ExplanationChanged'
import { ViaMark } from '../ViaMark'

interface PageHeadProps {
  item: DeskItem
  titleId: string
  /** Who raised the request, as the header names them. */
  author: string
  isHeld: boolean
  onReadExplanation: () => void
  /** Goes back to the list, on a phone. */
  onBack: (() => void) | undefined
  /** The header's buttons: the drawer's and the menu to decide. */
  children: ReactNode
}

/** The one bar over a request's page (the owner's mock v3): the title, who raised it and when on the left; the buttons on the right. A replaced explanation is said under it. */
export function PageHead({ item, titleId, author, isHeld, onReadExplanation, onBack, children }: PageHeadProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  // A time that cannot be read is said as the word alone, as the other header says it.
  const when = fmt.isTime(item.request.createdAt) ? fmt.relative(item.request.createdAt, t.time.justNow) : t.time.unknown
  return (
    <header className="page-head">
      <div className="page-head-row">
        {onBack === undefined ? null : (
          <IconButton icon="back" className="page-icon page-back" label={text.detail.back} onClick={onBack} />
        )}
        <div className="page-head-text">
          <h2 id={titleId}>{item.request.title}</h2>
          <p className="page-head-meta">
            <span>
              {author} · {when}
            </span>
            <ViaMark request={item.request} />
          </p>
        </div>
        <div className="page-head-act" role="group" aria-label={t.pagePlaces.tools}>
          {children}
        </div>
      </div>
      {isHeld ? <ExplanationChanged onRead={onReadExplanation} /> : null}
    </header>
  )
}
