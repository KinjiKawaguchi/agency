import '@/i18n/areas/pagePlaces'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import './drawer.css'

export type DrawerTab = 'thread' | 'comments'

interface PageDrawerProps {
  id: string
  tab: DrawerTab
  onTab: (tab: DrawerTab) => void
  onClose: () => void
  threadCount: number
  commentCount: number
  /** What the open tab shows, above the box to comment. */
  children: ReactNode
  /** The box to comment, at the foot of either tab. */
  composer: ReactNode
}

/** The drawer at the right of a request's page (over it, on a phone): the thread and the comments on the page, as two tabs, and the box to comment at its foot. */
export function PageDrawer({ id, tab, onTab, onClose, threadCount, commentCount, children, composer }: PageDrawerProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const tabs: ReadonlyArray<{ key: DrawerTab; label: string }> = [
    { key: 'thread', label: words.thread(threadCount) },
    { key: 'comments', label: words.comments(commentCount) },
  ]
  return (
    <aside id={id} className="page-drawer" aria-label={words.drawer}>
      <div className="page-drawer-head">
        <div className="page-drawer-tabs" role="tablist">
          {tabs.map((one) => (
            <button key={one.key} type="button" role="tab" id={`${id}-${one.key}`} aria-selected={tab === one.key} aria-controls={`${id}-panel`} onClick={() => onTab(one.key)}>
              {one.label}
            </button>
          ))}
        </div>
        <IconButton icon="close" className="request-icon is-quiet" label={words.close} onClick={onClose} />
      </div>
      <div id={`${id}-panel`} className="page-drawer-body" role="tabpanel" aria-labelledby={`${id}-${tab}`}>
        {children}
      </div>
      {composer}
    </aside>
  )
}
