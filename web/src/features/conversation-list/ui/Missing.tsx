import type { ConversationListAnswer } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import './conversationList.css'
import '@/i18n/areas/talk'

/** The teams the node could not read, so that an agent missing from the list is not taken for one that does not exist. */
export function Missing({ answer }: { answer: ConversationListAnswer }) {
  const { t } = useI18n()
  if (answer.unavailable.length === 0) return null
  return (
    <div className="talk-rule talk-missing" role="status">
      <p>{t.talk.teamsMissing}</p>
      <ul>
        {answer.unavailable.map((one) => (
          <li key={`${one.org}/${one.team}`}>{t.talk.missing(one.org, one.team)}</li>
        ))}
      </ul>
    </div>
  )
}
