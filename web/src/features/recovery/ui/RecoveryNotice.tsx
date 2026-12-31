import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { cancelCommandOf, isId, recoveriesOf } from '../model/recoveries'
import './recovery.css'

/**
 * A started recovery of an org that waits, at the top of the desk. The root's owner is told to cancel it, with the command; a
 * member of an org whose root key is on another node is only told that it is under way, and that its owner can cancel it. It has no way to be closed: it is there while the node says
 * the recovery waits, and goes when the node stops saying so (it was cancelled, or it took effect). Nothing is drawn for an
 * answer that has not come, which is why it takes the viewer once it is read.
 */
export function RecoveryNotice({ me }: { me: Me }) {
  const { t, fmt } = useI18n()
  const { recovery } = t.desk
  return (
    <>
      {recoveriesOf(me).map((one) => (
        <section key={one.org.id} className="recovery-notice" role={one.isRoot ? 'alert' : 'status'} aria-label={recovery.label}>
          <span className="recovery-mark" aria-hidden="true">{'\u26A0\uFE0E'}</span>
          <div className="recovery-body">
            <p>
              <strong>{one.isRoot ? recovery.started(one.org.label) : recovery.underway(one.org.label)}</strong>
            </p>
            {one.takesEffectAt !== undefined && fmt.isTime(one.takesEffectAt) ? <p>{recovery.canFinishFrom(fmt.dateTime(one.takesEffectAt))}</p> : null}
            {one.newRootKey === undefined ? null : <p>{recovery.newRootKey(one.newRootKey)}</p>}
            {one.replacesRecoveryKey ? <p>{recovery.replacesRecoveryKey}</p> : null}
            {one.isRoot ? (
              <p>
                {isId(one.org.id) ? (
                  <>
                    {recovery.ifNotYou} <code>{cancelCommandOf(one.org.id)}</code>
                  </>
                ) : (
                  // Only the command's name is given, so the sentence says for which org.
                  <>
                    {recovery.cancelByName[0]}
                    <code>{cancelCommandOf(one.org.id)}</code>
                    {recovery.cancelByName[1]}
                  </>
                )}
              </p>
            ) : (
              <p>{recovery.ownerCanCancel}</p>
            )}
          </div>
        </section>
      ))}
    </>
  )
}
