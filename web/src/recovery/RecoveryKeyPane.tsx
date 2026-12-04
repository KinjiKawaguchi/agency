import { useI18n } from '../i18n'
import { commandOf, type OrgKey } from './recoveryKeys'
import '../i18n/areas/settingsScreen'

/** What the node says of one org's key, and the way to make or replace it. Never a button that makes it, and never the key's words. */
function Block({ keyOf: orgKey }: { keyOf: OrgKey }) {
  const { t, fmt } = useI18n()
  const text = t.settingsScreen.recoveryKey
  const label = orgKey.org.label
  const made = orgKey.madeAt !== undefined && fmt.isTime(orgKey.madeAt) ? text.madeOn(label, fmt.dayWithYear(orgKey.madeAt)) : text.made(label)
  const sentence = orgKey.state === 'made' ? made : orgKey.state === 'notMade' ? text.notMade(label) : text.notKnown(label)
  return (
    <section className="device-card">
      <p>{sentence}</p>
      {orgKey.state === 'notKnown' ? null : (
        <>
          <p className="muted">{orgKey.state === 'made' ? text.toReplace : text.toMake}</p>
          <p>
            <code className="mono">{commandOf(orgKey)}</code>
          </p>
        </>
      )}
    </section>
  )
}

/** The open recovery key row: one block for each org whose root key this node holds, then, once, where the recovery words appear. */
export function RecoveryKeyPane({ keys }: { keys: readonly OrgKey[] }) {
  const { t } = useI18n()
  return (
    <>
      {keys.map((orgKey) => (
        <Block key={orgKey.org.id} keyOf={orgKey} />
      ))}
      <p className="muted">{t.settingsScreen.recoveryKey.words}</p>
    </>
  )
}
