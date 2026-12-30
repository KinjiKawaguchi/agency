import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import { draftCalls } from '@/api/calls/orgDraft'
import { useApi } from '@/api/context'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { draftOrg } from '@/rootchange/draft'
import type { Outcome } from '@/rootchange/review/flow'
import { useReview } from '@/rootchange/review/useReview'
import { draftCode } from '@/rootchange/review/verify'
import { printable } from '@/shared/printable'
import { DecideSheet } from '@/shared/sheet'
import { PlainButton } from '@/shared/ui/plain-button'
import { Counts, Changes } from './Changes'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartReview'
import './review.css'

type Props = { canWait: boolean; stale: boolean; close: () => void; done: () => void; replace: (base: DraftBase) => void }

function Rebuild({ canWait, close, replace }: Pick<Props, 'canWait' | 'close' | 'replace'>) {
  const api = useApi()
  const { t } = useI18n()
  const w = t.chartReview
  const { base, changes } = useDraft()
  const [error, warn] = useState<string>()
  const request = useRef<AbortController | undefined>(undefined)
  const [waiting, wait] = useState(false)
  useEffect(() => () => request.current?.abort(), [])
  const rebuild = async () => {
    const controller = new AbortController()
    request.current = controller
    wait(true)
    try {
      const { org, version } = base.definition
      const next = await api.calls(draftCalls).draftBase(org, controller.signal, canWait)
      if (controller.signal.aborted) return
      if (next.definition.org !== org || next.definition.version <= version || !/^[a-f0-9]{64}$/.test(next.digest)) {
        return warn(w.conflict)
      }
      draftOrg(next, changes, next.definition.at)
      replace(next)
      close()
    } catch (failure) {
      warn(writeFailureText(t, w.conflict, failure))
    } finally {
      wait(false)
    }
  }
  return <>
    {error && <p role="alert">{error}</p>}
    <PlainButton look="primary" disabled={waiting} onClick={rebuild}>{w.rebuild}</PlainButton>
  </>
}

function Notice({ state }: { state: Outcome }) {
  const { t } = useI18n()
  const w = t.chartReview
  const { step, error, approval, offer, again, message } = state
  const machine = offer?.terms.presence?.machine
  const notice = step === 'waiting' ? (machine ? w.waiting(printable(machine)) : w.mismatch) : w[step]
  const fine = ['ready', 'sending', 'reading', 'waiting', 'signed'].includes(step)
  return <div className="review-notice" role={fine ? 'status' : 'alert'}>
    {error ? writeFailureText(t, notice, error) : notice}
    {message && <p>{printable(message)}</p>}
    {again && <p>{w.again(printable(again))}</p>}
    {machine && step === 'ready' && <p>{w.before(printable(machine))}</p>}
    {machine && approval && (step === 'waiting' || step === 'unknown') && <strong><code>{draftCode(approval.draft)}</code></strong>}
  </div>
}

function Lines({ state }: { state: Outcome }) {
  const { t } = useI18n()
  const lines = state.offer?.terms.words
  if (!lines) return null
  return <details open={state.step === 'waiting' || state.step === 'mismatch'}>
    <summary>{t.chartReview.lines}</summary>
    {lines.map((line, index) => <code key={index}>{printable(line)}</code>)}
  </details>
}

export function Review(props: Props) {
  const { t } = useI18n()
  const w = t.chartReview
  const { base, changes } = useDraft()
  const { state, confirm, readAgain } = useReview({ base, changes, canWait: props.canWait }, props.stale)
  const { step } = state
  const busy = step === 'sending' || step === 'waiting'
  const signed = step === 'signed'
  const dismiss = signed ? props.done : props.close
  return createPortal(
    <DecideSheet title={w.title} hasCloseWord={false} onClose={() => { if (!busy) dismiss() }}>
      <Counts />
      <div className="review-body">
        <Changes browser={state.offer?.terms.custody === 'browser' && step !== 'mismatch'} close={busy || signed ? undefined : props.close} />
        <Lines state={state} />
      </div>
      <Notice state={state} />
      <div className="review-actions">
        {step === 'outdated' && <Rebuild {...props} />}
        {!busy && <PlainButton look="ghost" data-autofocus onClick={dismiss}>{signed ? w.done : w.cancel}</PlainButton>}
        {step === 'ready' && <PlainButton look="primary" onClick={confirm}>{w.approve(changes.length)}</PlainButton>}
        {step === 'unknown' && state.offer?.terms.presence && <PlainButton look="primary" onClick={readAgain}>{w.status}</PlainButton>}
      </div>
    </DecideSheet>, document.body)
}
