import type { ChangeKind } from '@/api/clientApi'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import './kind.css'

const ICONS = { added: 'add', changed: 'edit', removed: 'remove' } as const satisfies Record<ChangeKind, IconName>

/** What was done, or is to be done, by a shape and a colour. `label` says it where no word stands beside it. */
export const KindIcon = ({ kind, label }: { kind: ChangeKind; label?: string }) => (
  <span className="kind-mark" data-kind={kind} {...(label === undefined ? {} : { role: 'img', 'aria-label': label })}>
    <Icon name={ICONS[kind]} />
  </span>
)
