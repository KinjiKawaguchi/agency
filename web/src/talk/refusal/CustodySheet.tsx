import { DecideSheet } from '../../desk/inbox/DecideSheet'
import { useI18n } from '../../i18n'
import { IconButton } from '../../icons/IconButton'
import '../../i18n/areas/talkRefusal'

/**
 * What "How to fix" opens for a key this team does not take: why, and that nothing has to be removed. A browser's key is not taken by a team that takes hardware only, and
 * removing the browser would mend nothing, so the sheet has no way to remove it.
 */
export function CustodySheet({ onClose }: { onClose: () => void }) {
  const { t } = useI18n()
  const words = t.talkRefusal.custodySheet
  return (
    <DecideSheet title={words.title} onClose={onClose} hasCloseWord={false}>
      <p className="muted">{words.why}</p>
      <p className="muted">{words.keep}</p>
      <p className="talk-actions">
        <IconButton icon="close" onClick={onClose} data-autofocus />
      </p>
    </DecideSheet>
  )
}
