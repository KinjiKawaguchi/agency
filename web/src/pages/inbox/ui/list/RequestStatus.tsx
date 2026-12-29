import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { heldWords } from '../put-off/words'
import '@/i18n/areas/putOff'

export default function RequestStatus({ item: { hasChanged, held, inTalk } }: { item: DeskItem }) {
  const { t, fmt } = useI18n()
  if (hasChanged) return <span className="inbox-stand-in"><Icon name="refresh" />{t.putOff.changed}</span>
  if (held !== undefined) return <span className="inbox-waiting"><Icon name="clock" />{heldWords(t, fmt, held, new Date())}</span>
  if (inTalk === undefined) return null
  if (inTalk.isUnread) return <span className="inbox-replied">{t.putOff.unread}</span>
  return inTalk.repliedAt === undefined ? <span>{t.putOff.waiting}</span> : null
}
