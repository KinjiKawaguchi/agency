import type { DecisionEntry, Me } from '../../api/clientApi'
import { useApi } from '../../api/context'
import { ApiError } from '../../api/errors'
import { failureText } from '../../api/failure'
import { decisionQuery } from '../../api/queries'
import type { RequestOption, TeamView } from '../../api/teamview'
import { writeTail } from '../../api/writeFailure'
import { useI18n } from '../../i18n'
import { personOf } from '../../people/viewer'
import { errorOf } from '../../reading/reading'
import { useRead } from '../../reading/useRead'
import { printable } from '../../shared/printable'
import { decidedKeyOf, teamLabelOf } from '../decided'
import { Feed } from './Feed'
import { InboxItemSkeleton } from './InboxSkeleton'
import './item.css'

interface DecidedDetailProps {
  me: Me
  id: string
  /** The views of the teams read so far: the names of the people who wrote are theirs, where the decision's team is among them. */
  views: readonly TeamView[]
  onBack?: (() => void) | undefined
}

/** A recent decision, opened: the request it answered as it was when it was decided, read only, with the option chosen marked and the words sent with it. */
export function DecidedDetail({ me, id, views, onBack }: DecidedDetailProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.decided
  const api = useApi()
  const reading = useRead(decisionQuery(api, id))
  const back =
    onBack === undefined ? null : (
      <button type="button" className="inbox-back" onClick={onBack}>
        <span aria-hidden="true">‹ </span>
        {t.desk.inbox.detail.back}
      </button>
    )
  if (reading.status === 'unreadable') {
    const error = errorOf(reading.failures)
    return (
      <article className="inbox-item">
        {back}
        <p className="inbox-others" role="alert">
          {error instanceof ApiError && error.status === 404 ? text.missing : text.unreadable(failureText(t, error))}
        </p>
      </article>
    )
  }
  if (reading.status !== 'complete') return <InboxItemSkeleton />
  const entry = reading.value
  const view = views.find((one) => one.org === entry.org && one.team === entry.team)
  return (
    <article className="inbox-item" aria-labelledby={`decided-title-${entry.id}`}>
      {back}
      <DecidedHead me={me} entry={entry} />
      <div className="inbox-act">
        <DecidedBox entry={entry} />
      </div>
      {entry.request === undefined ? (
        <p className="inbox-others">{text.noRequest}</p>
      ) : (
        <div className="inbox-feed">
          <Feed item={{ key: decidedKeyOf(entry.id), request: entry.request, view, drafter: view === undefined ? undefined : personOf(view, entry.request.from /* shown-ok(lookup): the name whose person is looked for */) }} viewerId={me.account.id} />
        </div>
      )}
    </article>
  )
}

function DecidedHead({ me, entry }: { me: Me; entry: DecisionEntry }) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.decided
  const isRefused = entry.state.kind === 'refused'
  return (
    <header className="inbox-item-head">
      <div className="inbox-item-tags">
        <span className={`inbox-kind${isRefused ? ' is-failed' : ''}`}>{isRefused ? text.failed : text.tag}</span>
        <span className="inbox-tag">{teamLabelOf(me, entry)}</span>
      </div>
      <h2 id={`decided-title-${entry.id}`}>{titleOf(entry)}</h2>
      <p className="inbox-item-meta">
        <span>{text.decidedAt(fmt.relative(entry.decidedAt, t.time.justNow))}</span>
        {entry.relayedFor === undefined || entry.relayedFor.label.trim() === '' ? null : <span>{t.desk.recent.answeredFor(printable(entry.relayedFor.label))}</span>}
      </p>
      {entry.state.kind === 'refused' ? <p className="decided-detail">{writeTail(t, 409, entry.state.message)}</p> : null}
    </header>
  )
}

/** The request's title as it was, else the one the log kept, else what the decision answered. */
const titleOf = (entry: DecisionEntry): string => entry.request?.title ?? entry.title ?? entry.target

/** What was decided: the request's options with the chosen one marked, and the words sent with it. */
function DecidedBox({ entry }: { entry: DecisionEntry }) {
  const { t } = useI18n()
  const text = t.desk.inbox.decided
  const options = entry.request?.options ?? [] /* stand-in-ok(optional): a decision whose request the node did not keep has no options to show; what was chosen is said below */
  const isChosenShown = options.some((option) => option.key === entry.choice)
  return (
    <div className="inbox-box">
      {options.length === 0 ? null : <ChosenOptions options={options} choice={entry.choice} />}
      {entry.choice === undefined || isChosenShown ? null : <p className="decided-answer"><b>{t.desk.recent.chose(entry.choiceLabel ?? entry.choice)}</b></p>}
      {entry.text === '' ? null : (
        <div className="decided-words">
          <h3 className="inbox-note-label">{entry.choice === undefined ? text.yourComment : text.yourNote}</h3>
          <p className="inbox-post-text">{entry.text}</p>
        </div>
      )}
    </div>
  )
}

function ChosenOptions({ options, choice }: { options: readonly RequestOption[]; choice: string | undefined }) {
  const { t } = useI18n()
  const text = t.desk.inbox
  return (
    <ol className="inbox-options" aria-label={text.box.options}>
      {options.map((option, index) => {
        const isChosen = option.key === choice
        return (
          <li key={option.key} className={`inbox-option${isChosen ? ' is-picked' : ''}`} aria-current={isChosen ? 'true' : undefined}>
            <span className="inbox-option-key" aria-hidden="true">
              {index + 1}
            </span>
            <span className="inbox-option-body">
              <span className="inbox-option-name">
                {option.text}
                {isChosen ? <span className="inbox-rec is-chosen">{text.decided.chosen}</span> : null}
                {option.isRecommended ? <span className="inbox-rec">{text.box.recommended}</span> : null}
              </span>
              {option.detail === undefined ? null : <span className="inbox-option-detail">{option.detail}</span>}
            </span>
          </li>
        )
      })}
    </ol>
  )
}
