import { useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import type { ConfirmSendProps } from './ConfirmSend'
import { confirmSend } from './parts'
import './confirmPlace.css'

/** Escape cancels from anywhere in the page, as in the confirmation itself, and is nobody else's while this stands. */
function useCancelOnEscape(onCancel: () => void): void {
  const cancel = useRef(onCancel)
  useEffect(() => {
    cancel.current = onCancel
  })
  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.isComposing) return
      event.stopPropagation()
      cancel.current()
    }
    document.addEventListener('keydown', onKey, true)
    return () => document.removeEventListener('keydown', onKey, true)
  }, [])
}

/** What holds the wait for the confirmation, or the word that its files did not come: it can be cancelled, and signs nothing. */
function ConfirmStanding({ onCancel, children }: { onCancel: () => void; children: ReactNode }) {
  const { t } = useI18n()
  const text = t.desk.inbox.confirm
  useCancelOnEscape(onCancel)
  return (
    <section className="confirm-place" role="dialog" aria-label={text.label}>
      {children}
      <PlainButton look="ghost" onClick={onCancel}>
        {text.cancel}
      </PlainButton>
    </section>
  )
}

/** The confirmation, or what stands for it while its files are on their way or did not come. Only the confirmation itself signs. */
export function ConfirmPlace(props: ConfirmSendProps) {
  const { t } = useI18n()
  return (
    <OnDemandPart
      source={confirmSend}
      shape={
        <p className="muted" role="status">
          {t.app.loading}
        </p>
      }
      around={(standing) => <ConfirmStanding onCancel={props.onCancel}>{standing}</ConfirmStanding>}
    >
      {(ConfirmSend) => <ConfirmSend {...props} />}
    </OnDemandPart>
  )
}
