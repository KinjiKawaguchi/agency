import { useQueryClient } from '@tanstack/react-query'
import { chatFailureText } from '@/api/failure'
import type { ConversationListAnswer, ShownAgent } from '@/api/conversationAnswers'
import type { TalkAccess } from '@/entities/conversation'
import { useI18n } from '@/i18n'
import { LoadNotice } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import type { Choice, PlaceOf } from '../model/place'
import { wordsOfSearch, type NodeSearch } from '../model/useNodeSearch'
import type { OnChoose } from './AgentRow'
import { Chips } from './Chips'
import { LoadingRows } from './LoadingRows'
import { Missing } from './Missing'
import { Rows } from './Rows'
import { SearchLine } from './SearchLine'
import './conversationList.css'
import '@/i18n/areas/talk'

interface Found {
  shown: readonly ShownAgent[]
  search: NodeSearch
  query: string
  isNodeSearch: boolean
  chosen: readonly Choice[]
  onChange: (chosen: readonly Choice[]) => void
  markOf: (agent: Pick<ShownAgent, 'org'>) => string | undefined
  placeOf: PlaceOf
  onChoose: OnChoose | undefined
}

/** What stands under the search: the rows, their shape while the list is read, or why it could not be. */
export function ListBody({ access, ...found }: Found & { access: Exclude<TalkAccess, { status: 'none' }> }) {
  const { t } = useI18n()
  const queryClient = useQueryClient()
  if (access.status === 'loading') return <LoadingRows />
  if (access.status === 'available') return <Listed answer={access.list} {...found} />
  return (
    <LoadNotice line={chatFailureText(t, access.error)}>
      <PlainButton look="outline" onClick={() => void queryClient.refetchQueries({ predicate: (read) => read.state.status === 'error' })}>
        {t.talk.readAgain}
      </PlainButton>
    </LoadNotice>
  )
}

function Listed({ answer, shown, search, query, isNodeSearch, chosen, onChange, ...rows }: Found & { answer: ConversationListAnswer }) {
  const { t } = useI18n()
  const missing = answer.unavailable.length === 0 ? null : <Missing {...answer} />
  if (answer.agents.length === 0) {
    return (
      <>
        {missing}
        {/* "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent. */}
        {answer.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null}
      </>
    )
  }
  const isUnanswered = search.status === 'searching' || search.status === 'failed'
  return (
    <>
      <Chips chosen={chosen} onChange={onChange} />
      {missing}
      {isNodeSearch && wordsOfSearch(query) !== '' ? <SearchLine search={search} /> : null}
      {shown.length === 0 && !isUnanswered ? <p className="talk-no-match">{t.talk.head.nothingFound}</p> : <Rows agents={shown} {...rows} />}
    </>
  )
}
