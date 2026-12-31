import type { ChangeKind } from '@/api/clientApi'
import './kind.css'

/** What was done, or is to be done, by a shape and a colour. `label` says it where no word stands beside it. */
export const KindIcon = ({ kind, label }: { kind: ChangeKind; label?: string }) => (
  <span className="kind-mark" data-kind={kind} {...(label === undefined ? { 'aria-hidden': true } : { role: 'img', 'aria-label': label })} />
)
