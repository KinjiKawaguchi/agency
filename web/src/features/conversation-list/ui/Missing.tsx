import { useIsFetching, useQueryClient } from '@tanstack/react-query'
import type { ConversationListAnswer } from '@/api/conversationAnswers'
import { useApi } from '@/api/context'
import { conversationsQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainButton } from '@/shared/ui/plain-button'
import './conversationList.css'
import '@/i18n/areas/chatState'
import '@/i18n/areas/talk'

/** The teams the node could not read, so that an agent missing from the list is not taken for one that does not exist. */
export function Missing({ unavailable, agents }: ConversationListAnswer) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const me = completeOf(useRead({ ...meQuery(api), enabled: false }))
  const { queryKey } = conversationsQuery(api)
  const isReading = useIsFetching({ queryKey, exact: true }) > 0
  const readAgain = () => void queryClient.refetchQueries({ queryKey, exact: true }, { cancelRefetch: false })
  const teams = unavailable.map(({ org, team }) => {
    const label = me?.orgs.find(({ id }) => id === org)?.teams.find(({ id }) => id === team)?.label
      ?? agents.find((agent) => agent.org === org && agent.team === team)?.teamLabel
    return { key: `${org}/${team}`, label }
  })
  const lines = teams.flatMap(({ key, label }) => label === undefined ? [] : [{ key, what: t.chatState.agentsMissingFrom(label) }])
  const shown = teams.some(({ label }) => label === undefined) ? [...lines, { key: 'unnamed', what: t.chatState.agentsMissing }] : lines
  return (
    <div className="talk-missing" role="status">
      {shown.map(({ key, what }) => (
        <div key={key} className="talk-missing-row">
          <span><AlertMark />{what}</span>
          <PlainButton look="outline" disabled={isReading} onClick={readAgain}>{t.talk.readAgain}</PlainButton>
        </div>
      ))}
    </div>
  )
}
