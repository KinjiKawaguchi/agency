import '@/i18n/areas/inboxPage'
import '@/i18n/areas/openRequest'
import '@/i18n/areas/requestParts'
import '@/i18n/areas/putOff'
import type { ReactNode } from 'react'
import type { DeskItem } from '@/entities/request'
import { useOutbox } from '@/outbox/OutboxProvider'
import { PlainButton } from '@/shared/ui/plain-button'
import type { DecisionEntry, Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { failureText } from '@/api/failure'
import { decisionQuery, decisionsQuery } from '@/api/queries'
import type { TeamView } from '@/api/teamview'
import { writeTail } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { personOf } from '@/people/viewer'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { printable } from '@/shared/printable'
import { Sidebar } from '@/shared/sidebar'
import { WholeButton, type Whole } from '@/shared/whole'
import { WhoFace } from '@/entities/participant'
import { decidedKeyOf, teamLabelOf } from '../../model/decided'
import { namedIn } from '../../model/entries'
import { CardOf } from '../CardOf'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { CommentsButton } from './CommentsButton'
import { Feed, type FeedItem } from './Feed'
import { FirstPost } from './FirstPost'
import { HeadBar } from './HeadBar'
import { UnsentReceipt } from './UnsentReceipt'
import { DrawerFrame } from './places/DrawerFrame'
import { useDrawer } from './places/useDrawer'
import { SentCard } from './SentCard'
import { useWholeTitle } from './useWholeTitle'
import './item.css'
import './request.css'
import './requestWhole.css'

interface DecidedDetailProps {
  me: Me
  id: string
  /** The views of the teams read so far: the names of the people who wrote are theirs, where the decision's team is among them. */
  views: readonly TeamView[]
  /** Whether what is open has the whole window, kept by the page from one to the next. */
  whole: Whole
  onBack?: (() => void) | undefined
}

/** A recent decision, opened: what was decided, over the request it answered as it was then, read only; the comments are beside it, as an open request's are. */
export function DecidedDetail({ me, id, views, whole, onBack }: DecidedDetailProps) {
  const { t } = useI18n()
  const text = t.inboxPage.decided
  const api = useApi()
  const reading = useRead(decisionQuery(api, id))
  if (reading.status === 'unreadable') {
    const error = errorOf(reading.failures)
    return (
      <article className="inbox-item">
        {onBack === undefined ? null : (
          <button type="button" className="inbox-back" onClick={onBack}>
            <span aria-hidden="true">‹ </span>
            {t.inboxPage.detail.back}
          </button>
        )}
        <p className="inbox-others" role="alert">
          {error instanceof ApiError && error.status === 404 ? text.missing : text.unreadable(failureText(t, error))}
        </p>
      </article>
    )
  }
  if (reading.status !== 'complete') return <InboxItemSkeleton />
  const entry = reading.value
  const item = answeredOf(entry, views)
  return <Decided me={me} id={id} item={item} title={titleOf(entry)} whole={whole} onBack={onBack} meta={<DecidedMeta me={me} entry={entry} item={item} />} card={decidedCard(t, entry)} />
}

/** The request a decision answered, as the posts are drawn from it; none where the node did not keep it. */
function answeredOf(entry: DecisionEntry, views: readonly TeamView[]): FeedItem | undefined {
  const { request } = entry
  if (request === undefined) return undefined
  const view = views.find((one) => one.org === entry.org && one.team === entry.team)
  return { key: decidedKeyOf(entry.id), request, view, drafter: view === undefined ? undefined : personOf(view, request.from /* shown-ok(lookup): the name whose person is looked for */) }
}

type AnswerProps = Omit<DecidedDetailProps, 'views'>

interface ReceiptProps extends AnswerProps {
  item: DeskItem
  choice: string | undefined
  note: string
  onNext: (() => void) | undefined
}

/** The signed answer stays beside its request while the outbox and the inbox's own log report where it stands. */
export function Receipt({ item, me, id, choice, note, onNext, ...frame }: ReceiptProps) {
  const { t } = useI18n()
  const api = useApi()
  const outbox = useOutbox()
  const kept = outbox.entries.find((entry) => entry.id === id && entry.kind === 'answer')
  const log = useRead({ ...decisionsQuery(api), enabled: false })
  const entry = log.status === 'complete' ? log.value.entries.find((one) => one.id === id) : undefined
  const action = onNext === undefined ? null : <PlainButton look="outline" onClick={onNext}>{t.putOff.next}</PlainButton>
  const title = choice === undefined ? t.requestParts.replied : t.requestParts.decidedOn(choice)
  const isUnsent = kept !== undefined && (kept.phase !== 'sending' || kept.attempts > 0 || outbox.isPaused)
  const recordedRefusal = entry?.state.kind === 'refused' ? entry.state.message : undefined
  const showsLog = entry !== undefined && (recordedRefusal === undefined || kept?.phase !== 'failed')
  const card = showsLog ? decidedCard(t, entry, action) : isUnsent ? (
    <UnsentReceipt entry={kept} choice={choice} note={note} teamLabel={item.view.label} isPaused={outbox.isPaused} recordedRefusal={recordedRefusal} answeredFor={answeredFor(t, entry)} onRetry={() => outbox.sendAgain(id)} onDiscard={(choiceOnly) => outbox.discard(id, choiceOnly)} />
  ) : <SentCard title={title} action={action}>{note === '' ? null : <small>{note}</small>}</SentCard>
  const meta = <DecidedMeta me={me} item={item} entry={{ org: item.view.org, team: item.view.team, decidedAt: item.request.createdAt }} />
  return <Decided {...frame} id={id} me={me} item={item} title={item.request.title} meta={meta} card={card} />
}

function Decided({ me, id, item, title, meta, card, whole, onBack }: AnswerProps & { item: FeedItem | undefined; title: string; meta: ReactNode; card: ReactNode }) {
  const { t } = useI18n()
  const text = t.openRequest
  const { isOpen, set, sidebar } = useDrawer()
  const titleId = `decided-title-${id}`
  const wholeTitle = useWholeTitle(title)
  const drawerId = `decided-drawer-${id}`
  const count = item?.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  return (
    <article className="inbox-item is-request" aria-labelledby={titleId}>
      <div className="request-mid">
        <header className="request-head">
          <HeadBar titleId={titleId} title={title} titleRef={wholeTitle.heading} meta={meta} onBack={onBack}>
            <WholeButton isWhole={whole.whole === 'page'} words={{ enter: text.whole, leave: text.leaveWhole }} className="request-icon is-quiet" onToggle={() => whole.toggle('page')} />
            {item === undefined ? null : <CommentsButton count={count} canComment={false} isDrawn={isOpen} hasDraft={false} drawerId={drawerId} onPress={() => set(!isOpen)} />}
          </HeadBar>
        </header>
        <div className="request-scroll pane-scroll">
          {wholeTitle.line}
          <div className="request-body has-card">
            {card}
            {item === undefined ? <p className="inbox-others">{t.inboxPage.decided.noRequest}</p> : <FirstPost request={item.request} author={authorOf(item)} />}
          </div>
        </div>
      </div>
      <Sidebar sidebar={sidebar} id={`${drawerId}-side`} folded={null} hasOwnHide>
        {isOpen && item !== undefined ? (
          <DrawerFrame id={drawerId} count={count} onClose={() => set(false)}>
            {count === 0 ? null : <Feed item={item} viewerId={me.account.id} hasFirst={false} />}
          </DrawerFrame>
        ) : null}
      </Sidebar>
    </article>
  )
}

/** The request's title as it was, else the one the log kept, else what the decision answered. */
const titleOf = (entry: DecisionEntry): string => entry.request?.title ?? entry.title ?? entry.target

const authorOf = (item: FeedItem): string => item.drafter?.label ?? printable(item.request.from)

/** Who had asked, where the node kept the request; the team, and when it was decided. */
function DecidedMeta({ me, entry, item }: { me: Me; entry: Pick<DecisionEntry, 'org' | 'team' | 'decidedAt'>; item: FeedItem | undefined }) {
  const { t, fmt } = useI18n()
  return (
    <>
      {item === undefined ? null : (
        <>
          <WhoFace who={{ name: authorOf(item), kind: item.drafter?.kind }} size="xs" />
          <CardOf isPressed who={namedIn(item.view, item.drafter)}>
            <b className="request-from">{authorOf(item)}</b>
          </CardOf>
        </>
      )}
      <span className="request-team">{teamLabelOf(me, entry)}</span>
      <time className="request-when" dateTime={entry.decidedAt}>
        {fmt.relative(entry.decidedAt, t.time.justNow)}
      </time>
    </>
  )
}

/** What was decided, with the words sent with it and whom it was given for; or that the node refused it, and why. */
function answeredFor(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry | undefined): string | undefined {
  const label = entry?.relayedFor?.label
  return label === undefined || label.trim() === '' ? undefined : t.desk.recent.answeredFor(printable(label))
}

function decidedCard(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry, action?: ReactNode) {
  const text = t.requestParts
  const option = entry.choice === undefined ? undefined : (entry.choiceLabel ?? entry.request?.options.find((one) => one.key === entry.choice)?.text ?? entry.choice)
  const { state } = entry
  const isRefused = state.kind === 'refused'
  const sent = option !== undefined ? text.decidedOn(option) : entry.kind === 'answer' ? text.replied : text.commented
  const refused = option !== undefined ? text.notDecidedOn(option) : text.notSent
  const forWhom = answeredFor(t, entry)
  return (
    <SentCard title={isRefused ? refused : sent} isFailed={isRefused} action={action}>
      {isRefused ? <small>{writeTail(t, 409, state.message)}</small> : null}
      {entry.text === '' ? null : <small>{entry.text}</small>}
      {forWhom === undefined ? null : <small>{forWhom}</small>}
    </SentCard>
  )
}
