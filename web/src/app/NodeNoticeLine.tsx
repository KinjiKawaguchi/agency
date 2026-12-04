import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import type { IconName } from '../icons/names'
import { useNodeNotice, type NodeNotice } from './nodeNotice'

const ICONS: Record<NodeNotice['kind'], IconName> = { offline: 'plug', copy: 'copy', unread: 'clock' }

/**
 * The line at the top of the pane that says what is shown is a copy whose refresh failed, or has not been read, or that the node cannot be reached: the same on every screen, and quiet, and
 * there only when there is trouble. The region is always in the document, so that a screen reader hears the words when they are put in it, and it has no height while it is empty: the
 * line pushes the content down when it comes. The words are cut with an ellipsis when they do not fit.
 */
export function NodeNoticeLine() {
  const { t, fmt } = useI18n()
  const notice = useNodeNotice()
  const words = notice === undefined ? undefined : notice.kind === 'copy' ? t.app.notice.copy(fmt.dateTime(notice.since)) : t.app.notice[notice.kind]
  return (
    <div className="node-notice" role="status">
      {notice === undefined ? null : (
        <>
          <Icon name={ICONS[notice.kind]} />
          <span>{words}</span>
        </>
      )}
    </div>
  )
}
