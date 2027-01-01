import '@/i18n/areas/oneByOne'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { Me } from '@/api/clientApi'
import { useSigningState } from '@/device/useDecide'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { setConfirmBefore, shouldConfirm } from '@/features/confirm-before'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { useToast } from '@/shared/Toasts'
import { OnDemandPart } from '@/shared/lib/loading'
import { stopListening } from '@/shared/voice'
import type { Whole } from '@/shared/whole'
import type { Conditions } from '../../model/conditions'
import type { SignEntry } from '../../model/entries'
import type { ConfirmSendProps } from '../decide/ConfirmSend'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { explanationKey } from '../request/explanation/explanationKey'
import { useExplanationWatch } from '../request/explanation/useExplanationWatch'
import { useRichRequests } from '../request/explanation/useRichRequests'
import { openRequest, signDetail } from '../request/parts'
import { choiceOf, standingOf, type Choice } from './choice'
import { Dock, SignDock } from './Dock'
import { LastDone } from './LastDone'
import { grow, shrink } from './move'
import { Summary } from './Summary'
import { useAlone } from './useAlone'
import { useRun, type Run, type RunInput } from './useRun'
import { useRunKeys } from './useRunKeys'
import './run.css'

export interface RunScreenProps extends RunInput {
  me: Me
  conditions: Conditions
  /** Told which one is open, so that the list knows that it was seen. */
  onOpen: (key: string | undefined) => void
  /** Told as the screen is left, with the keys of what was settled. */
  onClose: (settled: readonly string[]) => void
}

/** The screen has the whole window: nothing in it asks for more. */
const NOT_WHOLE: Whole = { whole: undefined, toggle: () => undefined, leave: () => undefined }

/** The inbox gone through one request after another: each is read and settled in one place, over the whole window, and the next comes by itself. */
export function RunScreen({ me, conditions, onOpen, onClose, ...input }: RunScreenProps) {
  const { t } = useI18n()
  const text = t.oneByOne
  const run = useRun(input)
  const { open, settled, total, isOver } = run
  const box = useRef<HTMLElement>(null)
  const one = useRef<HTMLDivElement>(null)
  useAlone(box)
  useLayoutEffect(() => grow(box.current), [])
  // What had the focus went with the last request: it goes to the next one, or to what came of it all. One that was taken back is written on in its words, where they are in sight.
  useEffect(() => {
    const note = run.takenBack === open ? one.current?.querySelector<HTMLElement>('.dock-words textarea') : null
    const next = note ?? one.current
    next?.focus({ preventScroll: true })
    onOpen(open)
  }, [open])
  const isLeaving = useRef(false)
  const leave = (): void => {
    if (isLeaving.current) return
    isLeaving.current = true
    const cancelled = new Set(run.cancelPending())
    const closed = [...settled.keys()].filter((key) => !cancelled.has(key))
    shrink(box.current, () => onClose(closed))
  }
  // Nothing is left to do: the list comes back by itself once the last answer was sent.
  useEffect(() => {
    if (isOver) leave()
  }, [isOver])
  useRunKeys(box, { onLeave: leave, onUndo: run.undo, onSkip: run.skip })
  const item = input.items.find(({ key }) => key === open)
  const sign = input.signs.find(({ key }) => key === open)
  return (
    <section ref={box} className="run" role="dialog" aria-modal="true" aria-label={text.title}>
      <header className="run-head">
        <div className="run-way" role="progressbar" aria-label={text.progress} aria-valuemin={0} aria-valuemax={total} aria-valuenow={settled.size}>
          {Array.from({ length: total }, (_, place) => (
            <i key={place} data-done={place < settled.size ? '' : undefined} />
          ))}
        </div>
        <IconButton icon="close" label={text.close} onClick={leave} />
        <LastDone run={run} />
        <span className="run-left">{open === undefined ? text.done : text.left(total - settled.size)}</span>
      </header>
      <div className="run-one" key={open} ref={one} tabIndex={-1}>
        {item !== undefined ? <OneRequest me={me} item={item} draft={input.draftOf(item.key)} conditions={conditions} run={run} onDraft={input.onDraft} /> : sign !== undefined ? <OneChange me={me} entry={sign} run={run} /> : <Summary results={run.results} />}
      </div>
    </section>
  )
}

function useRequestActions(item: DeskItem, run: Run) {
  const { t } = useI18n()
  const toast = useToast()
  const signing = useSigningState(item.view.org)
  const { explanation } = item.request
  const isRich = useRichRequests(explanation !== undefined)
  const watching = useExplanationWatch(`${item.key}|${isRich}`, explanationKey(isRich ? explanation : undefined))
  // Only the first answer after the explanation was replaced and read again is asked back: every other can be taken back for a while instead.
  const [asked, setAsked] = useState<Choice>()
  const changed = asked !== undefined && standingOf(asked, [item]) !== 'same'
  useEffect(() => {
    if (asked === undefined || (!watching.isHeld && !changed)) return
    setAsked(undefined)
    if (changed && !watching.isHeld) toast(t.oneByOne.changed, 'error')
  }, [asked, changed, t, toast, watching.isHeld])
  const answer = (next: Draft): void => {
    stopListening()
    if (watching.isHeld) return
    if (!shouldConfirm(false, watching.isConfirmationForced)) return run.answer(item, next)
    watching.confirmationAsked()
    setAsked(choiceOf(item, next))
  }
  const comment = (_asComment: boolean, shownText?: string): void => {
    stopListening()
    if (!watching.isHeld) run.comment(item, shownText)
  }
  const isOff = watching.isHeld || signing === 'not-added' || signing === 'unsupported'
  return { signing, watching, asked: changed ? undefined : asked, setAsked, answer, comment, isOff }
}

/** One request, with what can be done with it at its foot. */
function OneRequest({ me, item, draft, conditions, run, onDraft }: { me: Me; item: DeskItem; draft: Draft; conditions: Conditions; run: Run; onDraft: RunInput['onDraft'] }) {
  const { signing, watching, asked, setAsked, answer, comment, isOff } = useRequestActions(item, run)
  const change = (next: Partial<Draft>): void => onDraft(item.key, next)
  const confirm: ConfirmSendProps | null = asked === undefined || watching.isHeld ? null : {
    item,
    draft: asked.draft,
    onCancel: () => setAsked(undefined),
    onSend: (isSkipped) => {
      setAsked(undefined)
      if (watching.isHeld) return
      if (isSkipped) setConfirmBefore(false)
      run.answer(item, asked.draft)
    },
  }
  return (
    <OnDemandPart source={openRequest} shape={<InboxItemSkeleton />}>
      {(InboxItem) => (
        <InboxItem
          me={me}
          item={item}
          confirm={confirm}
          draft={draft}
          signing={signing}
          conditions={conditions}
          onConditionsChange={undefined}
          onChange={change}
          onSend={comment}
          isHeld={watching.isHeld}
          onReadExplanation={watching.read}
          whole={NOT_WHOLE}
          sendPlaces={null}
          onPutOff={(until, asked) => run.putOff(item, until, asked)}
          dock={(acts) => <Dock {...acts} item={item} draft={draft} isOff={isOff} onChange={change} onAnswer={answer} onSkip={run.skip} />}
        />
      )}
    </OnDemandPart>
  )
}

/** One change that waits for a signature. Approving it is confirmed first, always, and cannot be taken back. */
const OneChange = ({ me, entry, run }: { me: Me; entry: SignEntry; run: Run }) => (
  <OnDemandPart source={signDetail} shape={<InboxItemSkeleton />}>
    {(SignDetail) => <SignDetail me={me} entry={entry} whole={NOT_WHOLE} dock={(approve) => <SignDock approve={approve} onSkip={run.skip} />} onApproved={() => run.approved(entry)} />}
  </OnDemandPart>
)
