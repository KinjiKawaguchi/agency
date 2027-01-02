import '@/i18n/areas/inboxPage'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useState } from 'react'
import type { DecisionEntry, Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { decisionsQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { isFailedAnswer } from '@/entities/request'
import { Icon } from '@/icons/Icon'
import { errorOf, useRead } from '@/shared/reading'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { useOutbox, type KeptDecision } from '@/entities/outbox'
import { pauseSaid } from '../../model/signInPause'
import { isCovered, needleOf, type Conditions } from '../../model/conditions'
import { GroupBody, GroupHead } from './GroupHead'
import { decidedKeyOf, teamLabelOf } from '../../model/decided'

// Only an open group needs its rows. Keep the count and warnings with the group in case those files do not arrive.
export const decisionRows = onDemand(async () => (await import('./DecisionRows')).DecisionRows)

/** Whether a kept decision meets the conditions: the same as a decision of the log, and one that cannot go stays in sight. */
function keptMeetsConditions(me: Me, entry: KeptDecision, conditions: Conditions): boolean {
  if (entry.phase === 'failed') return true
  if (conditions.kind !== 'all' || !isCovered(conditions, { org: entry.org, team: entry.team })) return false
  const needle = needleOf(conditions.query)
  // Stryker disable next-line ConditionalExpression,StringLiteral: an empty needle is in every text, so this line only spares building it
  if (needle === '') return true
  return [entry.itemTitle, entry.chosenLabel ?? '' /* stand-in-ok(optional): a decision with words only has no option chosen */, entry.text, teamLabelOf(me, entry)].join('\n').toLowerCase().includes(needle)
}

/**
 * Whether a decision of the log meets the conditions the inbox is narrowed by. The log does not say which kind a request was or who raised it, so a
 * kind that is asked for leaves the decisions that went through out, and of the filter only an org or a team covers one: a person does not.
 */
function meetsConditions(me: Me, entry: DecisionEntry, conditions: Conditions): boolean {
  // A decision that did not get through (refused) stays in sight whatever narrows the list.
  if (entry.state.kind === 'refused') return true
  if (conditions.kind !== 'all' || !isCovered(conditions, { org: entry.org, team: entry.team })) return false
  const needle = needleOf(conditions.query)
  // Stryker disable next-line ConditionalExpression,StringLiteral: an empty needle is in every text, so this line only spares building it
  if (needle === '') return true
  return [entry.title ?? entry.target, entry.choiceLabel ?? entry.choice ?? '' /* stand-in-ok(optional): a decision may carry text only */, entry.text, teamLabelOf(me, entry)].join('\n').toLowerCase().includes(needle)
}

interface RecentDecisionsProps {
  me: Me
  /** What narrows the inbox: the decisions shown are the ones that meet it. */
  conditions: Conditions
  /** Whether the viewer folded or unfolded the group, which then holds; nothing until they have. */
  isFolded: boolean | undefined
  onFold: (isFolded: boolean) => void
  /** The key of what is open beside the list: a decision opened from here is marked. */
  selected: string | undefined
  /** Opens a decision by its key, to read the request it answered. */
  onOpen: (key: string) => void
}

/** What was handled: the decisions made lately, with where each one stands. The answered requests have left the list, and these are folded under their name at its end. */
export function RecentDecisions({ me, conditions, isFolded, onFold, selected, onOpen }: RecentDecisionsProps) {
  const { t } = useI18n()
  const api = useApi()
  const log = useRead(decisionsQuery(api))
  const [isExpanded, setIsExpanded] = useState(false)
  const outbox = useOutbox()
  if (log.status === 'unreadable') return <p className="muted" role="alert">{t.desk.recent.unavailable(failureText(t, errorOf(log.failures)))}</p>
  if (log.status !== 'complete') return <Loading quiet><Skeleton kind="box" /></Loading>
  // A decision kept here is in the log as soon as the node takes it: it is told once, as the kept one while it is kept.
  // A task's priority or a new task is told only when it cannot go: while it is on its way the page shows nothing of it. A message that did not go is told in its conversation.
  const kept = outbox.entries.filter((entry): entry is KeptDecision => entry.kind !== 'message' && !isFailedAnswer(entry) && (entry.kind === 'answer' || entry.phase === 'failed') && keptMeetsConditions(me, entry, conditions))
  const keptIds = new Set(outbox.entries.map((entry) => entry.id))
  const entries = log.value.entries.filter((entry) => !keptIds.has(entry.id) && meetsConditions(me, entry, conditions))
  const count = kept.length + entries.length
  if (count === 0) return null
  const pause = pauseSaid(outbox.isPaused, kept)
  // Until the viewer folds or unfolds it the group is folded, but for two that open it: a decision of this browser that cannot go or waits to be sent again, and the decision that is open beside the list.
  const isStuck = kept.some((entry) => entry.phase !== 'sending') || pause.where !== 'none'
  const holdsOpen = entries.some((entry) => decidedKeyOf(entry.id) === selected)
  // While words are searched the group is open, as the groups of requests are.
  const isShut = (isFolded ?? !(isStuck || holdsOpen)) && needleOf(conditions.query) === ''
  const failures = [...kept.flatMap((entry) => (entry.phase === 'failed' ? [entry.code] : [])), ...entries.flatMap(({ state }) => (state.kind === 'refused' ? [state.code] : []))]
  const hasFailed = failures.length > 0
  const failedTag = hasFailed ? <span className="decided-tag tag-failed">{failures.every(isOutcomeUnknown) ? t.inboxPage.decided.unknown : t.inboxPage.decided.failed}</span> : null
  return (
    <section className="recent" aria-label={t.inboxPage.decided.title}>
      <GroupHead mark={<Icon name="handled" />} label={t.inboxPage.decided.title} count={count} isFolded={isShut} onToggle={() => onFold(!isShut)}>
        {isShut ? failedTag : null}
      </GroupHead>
      <GroupBody folded={isShut}>
        <OnDemandPart source={decisionRows} shape={<Loading quiet><Skeleton kind="box" /></Loading>} around={(standing) => (
          <>
            {failedTag}
            {pause.where === 'none' ? null : <p className="decided-detail decided-pause" role="status">{t.inboxPage.decided.signInEnded}</p>}
            {standing}
          </>
        )}>
          {(Rows) => <Rows me={me} kept={kept} entries={entries} selected={selected} onOpen={onOpen} pause={pause} isExpanded={isExpanded} onExpand={() => setIsExpanded(true)} />}
        </OnDemandPart>
      </GroupBody>
    </section>
  )
}
