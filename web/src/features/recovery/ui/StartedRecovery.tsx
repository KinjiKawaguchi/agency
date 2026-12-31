import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Command } from '@/shared/ui/command'
import { Info } from '@/shared/ui/info'
import { cancelCommandOf, type Recovery } from '../model/recoveries'
import '@/i18n/areas/recoveryPage'

/** What a recovery is, as far as the node says: a new root key moves the org, and a new recovery key alone changes the words. */
const kindOf = (recovery: Recovery): 'moving' | 'replacing' | 'other' => (recovery.newRootKey !== undefined ? 'moving' : recovery.replacesRecoveryKey ? 'replacing' : 'other')

/** A recovery of an org of this node that was started and waits, with the command that cancels it. It cannot be closed: it goes when the node no longer says that one waits. */
export function StartedRecovery({ recovery }: { recovery: Recovery }) {
  const { t, fmt } = useI18n()
  const text = t.recoveryPage.started
  const kind = kindOf(recovery)
  const { takesEffectAt, newRootKey } = recovery
  return (
    <section className="rk-started" role="alert" aria-label={t.desk.recovery.label}>
      <div className="rk-started-head">
        <AlertMark />
        <h3>{text.titles[kind](recovery.org.label)}</h3>
        {newRootKey === undefined ? null : (
          <Info label={text.details} isTrouble>
            <span>{t.desk.recovery.newRootKey(newRootKey)}</span>
            {recovery.replacesRecoveryKey ? <span>{t.desk.recovery.replacesRecoveryKey}</span> : null}
          </Info>
        )}
      </div>
      <p>
        {text.used}
        {takesEffectAt !== undefined && fmt.isTime(takesEffectAt) ? <> {t.desk.recovery.canFinishFrom(fmt.dateTime(takesEffectAt))}</> : null}
        {kind === 'other' ? null : <> {text.finished[kind]}</>}
      </p>
      <p>{text.cancel}</p>
      <Command>{cancelCommandOf(recovery.org.id)}</Command>
    </section>
  )
}
