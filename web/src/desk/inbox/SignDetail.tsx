import { useState } from 'react'
import { useI18n } from '../../i18n'
import { describeChange } from '../../rootchange/describe'
import { useHeldNames } from '../../rootchange/useHeldNames'
import { placeLabelOf } from './entries'
import type { SignEntry } from './entries'

/** A change that waits for the root key's signature, opened: it cannot be signed in a browser, so what is shown is the command that signs it on the root key's node. */
export function SignDetail({ entry }: { entry: SignEntry }) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const names = useHeldNames([entry.change])
  const [isCopied, setIsCopied] = useState(false)
  const copy = () => {
    void navigator.clipboard?.writeText('agency root-sign').then(() => setIsCopied(true), () => undefined)
  }
  return (
    <article className="inbox-item" aria-labelledby={`sign-title-${entry.key}`}>
      <header className="inbox-item-head">
        <div className="inbox-item-tags">
          <span className="inbox-kind">{text.kinds.sign}</span>
          <span className="inbox-tag">{placeLabelOf(entry)}</span>
        </div>
        <h2 id={`sign-title-${entry.key}`}>{describeChange(entry.change, t.desk.rootChanges, names)}</h2>
        <p className="inbox-item-meta">{fmt.relative(entry.change.receivedAt, t.time.justNow)}</p>
      </header>
      <div className="inbox-box">
        <p>{text.detail.signHere}</p>
        <div className="inbox-cmd">
          <code>agency root-sign</code>
          <button type="button" className="btn quiet" onClick={copy}>
            {text.detail.copy}
          </button>
        </div>
        {isCopied ? <p className="hint">{text.detail.copied}</p> : null}
      </div>
    </article>
  )
}
