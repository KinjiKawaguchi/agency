import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { NoticeThings } from '@/shared/ui/notice-things'
import { cancelCommandOf, isId, recoveriesOf, type Recovery } from '../model/recoveries'
import './recovery.css'

/** What is said of one recovery: to the root's owner, how to cancel it, with the command; to a member of an org whose root key is on another node, that it is under way, and that its owner can cancel it. */
function Said({ one }: { one: Recovery }) {
  const { t, fmt } = useI18n()
  const { recovery } = t.desk
  return (
    <>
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
    </>
  )
}

const Mark = () => <span className="recovery-mark" aria-hidden="true">{'\u26A0\uFE0E'}</span>

/** One warning for many recoveries: how many, from when the first can be finished, and a row for each, which unfolds to what is said of one alone. Those this viewer can cancel come first, and say while they are closed that a press shows how. */
function Many({ all }: { all: readonly Recovery[] }) {
  const { t, fmt } = useI18n()
  const { recovery } = t.desk
  const own = all.filter((one) => one.isRoot)
  const sorted = [...own, ...all.filter((one) => !one.isRoot)]
  // The wire has one form of a time, in which the text of an earlier one sorts first.
  const [first] = all.flatMap(({ takesEffectAt }) => (takesEffectAt !== undefined && fmt.isTime(takesEffectAt) ? [takesEffectAt] : [])).sort()
  return (
    <section className="recovery-notice" aria-label={recovery.label}>
      <Mark />
      {/* Only what is said of them all is the alert: with the rows in it, each one that unfolds would have all of them read aloud again. Another org makes it a new one, so that it is read then too. */}
      <div key={JSON.stringify(sorted.map((one) => one.org.id))} className="recovery-body" role={own.length > 0 ? 'alert' : 'status'} aria-label={recovery.label}>
        <p>
          <strong>{recovery.startedMany(fmt.integer(all.length))}</strong>
        </p>
        {first === undefined ? null : <p>{recovery.firstCanFinishFrom(fmt.dateTime(first))}</p>}
      </div>
      <ul className="recovery-list">
        <NoticeThings things={sorted.map((one) => ({ key: one.org.id, name: one.org.label, at: one.isRoot ? recovery.howToCancel : undefined, why: <Said one={one} /> }))} />
      </ul>
    </section>
  )
}

/**
 * The started recoveries that wait, at the top of the desk. They have no way to be closed: they are there while the node says a recovery waits, and go when the node stops saying so (it was
 * cancelled, or it took effect). Nothing is drawn for an answer that has not come, which is why it takes the viewer once it is read.
 */
export function RecoveryNotice({ me }: { me: Me }) {
  const { t } = useI18n()
  const all = recoveriesOf(me)
  const [only] = all
  if (only === undefined) return null
  if (all.length > 1) return <Many all={all} />
  return (
    <section className="recovery-notice" role={only.isRoot ? 'alert' : 'status'} aria-label={t.desk.recovery.label}>
      <Mark />
      <div className="recovery-body">
        <Said one={only} />
      </div>
    </section>
  )
}
