import type { ShownAgent } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import '@/i18n/areas/talkRefusal'
import './undelivered.css'

/** Both the agent list and the menu mark only the last message the home node says did not arrive. */
export function hasUndelivered({ last }: ShownAgent): boolean {
  return last?.kind === 'message' && (last.state === 'expired' || last.state === 'refused')
}

export function Undelivered() {
  const { t } = useI18n()
  const label = t.talkRefusal.undelivered
  return <span className="talk-undelivered" role="img" aria-label={label} title={label}><AlertMark /></span>
}
