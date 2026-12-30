import '@/i18n/areas/openRequest'
import { Link, useNavigate } from '@tanstack/react-router'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { Me } from '@/api/clientApi'
import { draftOf, DraftStorageProvider, givenBack, type Draft } from '@/entities/draft'
import { WhoFace } from '@/entities/participant'
import { canDecide, type DeskItem, openItems } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { useOutbox } from '@/outbox/OutboxProvider'
import { OnDemandPart, onDemand } from '@/shared/lib/loading'
import { useSteps } from '@/shared/lib/steps'
import { printable } from '@/shared/printable'
import { isSendKey } from '@/shared/sendKey'
import { useEscape } from '@/shared/whole'
import { useTeams } from '@/teams/useTeams'
import { actionsOf } from '../decide/actions'
import { ConfirmPlace } from '../decide/ConfirmPlace'
import { decideBox } from '../decide/parts'
import { useDecision } from '../decide/useDecision'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { ExplanationChanged } from '../request/explanation/ExplanationChanged'
import { FirstPost } from '../request/FirstPost'
import { MissingRequest } from '../request/MissingRequest'
import type { RecoverAnswer } from '../request/ReceiptCard'
import { WhoAnswers } from '../request/RequestHead'
import { useRequestRead } from '../request/useRequestRead'
import { ViaLine, ViaMark } from '../ViaMark'
import '../request/item.css'
import './side.css'

const receiptCard = onDemand(async () => (await import('../request/ReceiptCard')).ReceiptCard)

interface Answer {
  item: DeskItem
  id: string
  choice: string | undefined
  note: string
  account: string
}

/** Only the current request's own confirmation can send a decision. The page keeps its keyboard. */
function AnswerHere({ item, decision }: { item: DeskItem; decision: ReturnType<typeof useDecision> }) {
  const { t } = useI18n()
  const { draft, change, watching, signing, requestSend } = decision
  const send = () => requestSend(false)
  return (
    <OnDemandPart source={decideBox} shape={<p role="status">{t.app.loading}</p>}>
      {(DecideBox) => (
        <div onKeyDown={(event) => {
          if (event.defaultPrevented || !isSendKey(event.nativeEvent)) return
          event.preventDefault()
          if (!event.repeat && signing !== 'not-added' && signing !== 'unsupported' && actionsOf(item, draft).isPrimaryReady) send()
        }}>
          <DecideBox showNote item={item} draft={draft} signing={signing} isHeld={watching.isHeld} onChange={change} onSend={send} />
        </div>
      )}
    </OnDemandPart>
  )
}

function RequestBody({ item, answer, decision, isCurrent, me, recover }: { item: DeskItem; answer: Answer | undefined; decision: ReturnType<typeof useDecision>; isCurrent: boolean; me: Me | undefined; recover: RecoverAnswer }) {
  const { t, fmt } = useI18n()
  const { request, drafter } = item
  const author = drafter?.label ?? printable(request.from)
  return (
    <div className="beside-body">
      <h2>{request.title}</h2>
      <div className="beside-from">
        <WhoFace who={{ name: author, kind: drafter?.kind }} size="xs" />
        <b>{author}</b>
        <span>{item.view.label}</span>
        <span>{fmt.isTime(request.createdAt) ? fmt.relative(request.createdAt, t.time.justNow) : t.time.unknown}</span>
        <ViaMark request={request} />
      </div>
      <ViaLine request={request} />
      <WhoAnswers item={item} />
      {decision.watching.isHeld ? <ExplanationChanged onRead={decision.watching.read} /> : null}
      <FirstPost request={request} author={author} />
      {answer !== undefined && me !== undefined ? (
        <OnDemandPart source={receiptCard} shape={null}>
          {(ReceiptCard) => <ReceiptCard me={me} id={answer.id} choice={answer.choice} note={answer.note} teamLabel={item.view.label} onRecover={recover} />}
        </OnDemandPart>
      ) : isCurrent && canDecide(item) ? <AnswerHere item={item} decision={decision} /> : null}
    </div>
  )
}

/** Keep the page's place, including the keyboard focus of a link that opened the request. */
function usePanel(close: () => void) {
  const panel = useRef<HTMLElement>(null)
  useEscape(true, close, true)
  useLayoutEffect(() => {
    const opener = document.activeElement
    const side = panel.current
    side?.focus({ preventScroll: true })
    return () => {
      if (opener instanceof HTMLElement && side?.contains(document.activeElement)) queueMicrotask(() => opener.focus({ preventScroll: true }))
    }
  }, [])
  return panel
}

/** One request over a phone page or at its side. A link that cannot be resolved never silently opens another request. */
export default function RequestSide({ selected }: { selected: string }) {
  const { t } = useI18n()
  const words = t.openRequest
  const navigate = useNavigate()
  const steps = useSteps()
  const close = () => steps.isStep ? steps.back() : void navigate({ to: '.', search: (prev) => ({ ...prev, request: undefined }), replace: true, resetScroll: false })
  const panel = usePanel(close)
  const read = useTeams()
  const current = openItems(read.teams).find((item) => item.key === selected)
  const requestRead = useRequestRead(selected, read, current)
  const outbox = useOutbox()
  const [lastAnswer, setAnswer] = useState<Answer>()
  const answer = lastAnswer?.item.key === selected && lastAnswer.account === read.me?.account.id ? lastAnswer : undefined
  useEffect(() => outbox.onDiscard(({ id }) => setAnswer((now) => now?.id === id ? undefined : now)), [outbox])
  const decision = useDecision(answer === undefined ? current : undefined, (item, _draft, kept) => setAnswer({ item, id: kept.id, choice: kept.chosenLabel, note: kept.text, account: kept.envelope.body.account }))
  const recover = (key: string, draft: Draft): void => {
    decision.setDrafts((now) => new Map([...now, [key, givenBack(draftOf(now, key), draft)]]))
    setAnswer(undefined)
  }
  const item = answer?.item ?? current ?? requestRead.reported ?? requestRead.previous
  return (
    <DraftStorageProvider value={decision.draftStorage}>
      <aside className="request-side" ref={panel} tabIndex={-1} aria-label={item?.request.title ?? words.request}>
        <header>
          <span>{words.request}</span>
          {current === undefined ? null : <Link to="/desk" search={{ item: selected }}><Icon name="outside" />{words.openInInbox}</Link>}
          <IconButton icon="close" label={words.closeRequest} onClick={close} />
        </header>
        {item !== undefined ? <RequestBody item={item} answer={answer} decision={decision} isCurrent={current !== undefined} me={read.me} recover={recover} /> : requestRead.waitingForSignIn ? null : read.isLoading ? <InboxItemSkeleton /> : <MissingRequest isUnread={!requestRead.isGone} />}
      </aside>
      {decision.confirm === null ? null : <ConfirmPlace {...decision.confirm} />}
    </DraftStorageProvider>
  )
}
