import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Input } from '@/shared/ui/input'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import type { Conditions, KindFilter } from '../../../model/conditions'
import { KIND_ICONS } from '../kindIcons'
import { LIST_KINDS } from '../../../model/kinds'

export interface SearchAndKindsProps {
  conditions: Conditions
  onChange: (next: Conditions) => void
}

/** The search over the list, and the kinds of request it can be narrowed to. */
export function SearchAndKinds({ conditions, onChange }: SearchAndKindsProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  return (
    <>
      <div className="inbox-search">
        <Icon name="search" />
        <Input type="search" value={conditions.query} placeholder={text.search} aria-label={text.search} autoComplete="off" onChange={(event) => onChange({ ...conditions, query: event.target.value })} />
      </div>
      <ToggleGroup
        className="inbox-kinds"
        aria-label={text.kindsLabel}
        variant="outline"
        size="sm"
        value={[conditions.kind]}
        onValueChange={([kind]) => {
          // A press on the kind that is on would leave none: it stays on.
          if (kind !== undefined) onChange({ ...conditions, kind: kind as KindFilter })
        }}
      >
        <ToggleGroupItem value="all">{text.kinds.all}</ToggleGroupItem>
        {LIST_KINDS.map((kind) => (
          <ToggleGroupItem key={kind} value={kind}>
            <Icon name={KIND_ICONS[kind]} />
            {text.kinds[kind]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </>
  )
}
