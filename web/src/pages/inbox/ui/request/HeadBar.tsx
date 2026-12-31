import '@/i18n/areas/inboxPage'
import '@/i18n/areas/openRequest'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import './requestHead.css'

interface HeadBarProps {
  titleId: string
  title: string
  /** Takes the title, to tell whether it is drawn whole (useWholeTitle). */
  titleRef?: (heading: HTMLElement | null) => void
  /** The line under the title: who it is from, and when. */
  meta: ReactNode
  /** Goes back to the list, on a phone. */
  onBack: (() => void) | undefined
  /** What can be done with what is open: the buttons at the right. */
  children: ReactNode
}

/** The bar over what is open beside the list: a request, a decision made, a change to sign. */
export function HeadBar({ titleId, title, titleRef, meta, onBack, children }: HeadBarProps) {
  const { t } = useI18n()
  return (
    <div className="request-head-row">
      {onBack === undefined ? null : <IconButton icon="back" className="request-icon is-quiet" label={t.inboxPage.detail.back} onClick={onBack} />}
      <div className="request-head-text">
        <h2 id={titleId} ref={titleRef}>
          {title}
        </h2>
        <div className="request-meta">{meta}</div>
      </div>
      <div className="request-head-act" role="group" aria-label={t.openRequest.tools}>
        {children}
      </div>
    </div>
  )
}
