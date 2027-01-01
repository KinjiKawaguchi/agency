import { useIsFetching, useQueryClient } from '@tanstack/react-query'
import type { ConversationListAnswer } from '@/api/conversationAnswers'
import { useApi } from '@/api/context'
import { conversationsQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { NoticeNames } from '@/shared/NoticeNames'
import { completeOf, useRead } from '@/shared/reading'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainButton } from '@/shared/ui/plain-button'
import './conversationList.css'
import '@/i18n/areas/chatState'
import '@/i18n/areas/talk'
import '@/i18n/areas/unreadTeams'

/** The teams the node could not read, so that an agent missing from the list is not taken for one that does not exist: one line for them all, which names the one or opens the list of the many. */
export function Missing({ unavailable, agents }: ConversationListAnswer) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const me = completeOf(useRead({ ...meQuery(api), enabled: false }))
  const { queryKey } = conversationsQuery(api)
  const isReading = useIsFetching({ queryKey, exact: true }) > 0
  const readAgain = () => void queryClient.refetchQueries({ queryKey, exact: true }, { cancelRefetch: false })
  const names = unavailable.flatMap(({ org, team }) => {
    const name = me?.orgs.find(({ id }) => id === org)?.teams.find(({ id }) => id === team)?.label
      ?? agents.find((agent) => agent.org === org && agent.team === team)?.teamLabel
    return name === undefined ? [] : [{ key: `${org}/${team}`, name }]
  })
  const [first] = names
  const words = t.chatState
  const count = unavailable.length
  const unnamed = count - names.length
  const said = count > 1 ? words.agentsMissingFromMany(count) : first === undefined ? words.agentsMissing : words.agentsMissingFrom(first.name)
  return (
    <div className={count > 1 ? 'talk-missing is-many' : 'talk-missing'} role="status">
      {count > 1 && first !== undefined ? (
        <NoticeNames said={said} label={t.unreadTeams.about} names={unnamed === 0 ? names : [...names, { key: '', name: words.agentsMissingUnnamed(unnamed) }]} />
      ) : (
        <span><AlertMark />{said}</span>
      )}
      <PlainButton look="outline" disabled={isReading} onClick={readAgain}>{t.talk.readAgain}</PlainButton>
    </div>
  )
}
