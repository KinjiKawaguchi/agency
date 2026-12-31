import '@/i18n/areas/pagePlaces'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { useNewestInView } from './useNewestInView'
import './drawer.css'

interface DrawerFrameProps {
  id: string
  /** How many comments there are: the list opens at the newest. */
  count: number
  /** The newest one is the viewer's own: the list goes to it from anywhere. */
  isNewestMine?: boolean
  /** A comment was asked for, which the list shows instead of the newest. */
  hasMarked?: boolean
  onClose: () => void
  /** Beside the heading: what is to be known of the comments, behind a mark. */
  about?: ReactNode
  /** The comments. */
  children: ReactNode
  /** Where one more is written. */
  foot?: ReactNode
}

/** The comments beside what is open: their name, the button that closes them, and the list, which opens at the newest. */
export function DrawerFrame({ id, count, isNewestMine = false, hasMarked = false, onClose, about, children, foot }: DrawerFrameProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const { list, onScroll } = useNewestInView(count, isNewestMine, hasMarked)
  return (
    <aside id={id} className="page-drawer" aria-label={words.drawer}>
      <div className="page-drawer-head">
        <h3>{words.drawer}</h3>
        {about}
        <IconButton icon="close" className="request-icon is-quiet" label={words.close} onClick={onClose} />
      </div>
      <div className="page-drawer-body" ref={list} onScroll={onScroll}>
        {children}
        {count === 0 ? <p className="page-empty">{words.noComments}</p> : null}
      </div>
      {foot}
    </aside>
  )
}
