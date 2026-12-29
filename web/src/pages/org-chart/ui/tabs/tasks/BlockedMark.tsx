import type { ShownTicket } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import '@/i18n/areas/unitTasks'
import './blocked.css'

export function BlockedMark({ ticket }: { ticket: ShownTicket }) {
  const { t } = useI18n()
  if (ticket.blocked === undefined) return null
  return <span className="ut-blocked">{t.unitTasks.row.blocked}</span>
}
