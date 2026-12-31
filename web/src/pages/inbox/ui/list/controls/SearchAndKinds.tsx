import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Input } from '@/shared/ui/input'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import type { Conditions, KindFilter } from '../../../model/conditions'
import { KIND_ICONS } from '../kindIcons'
import { LIST_KINDS } from '../../../model/kinds'
import { RunStart, type StartRun } from '../../run/RunStart'

export interface SearchAndKindsProps {
  conditions: Conditions
  onChange: (next: Conditions) => void
  /** Goes through what the list shows one after another; none where fewer than two wait. */
  onStart: StartRun | undefined
}

/** The search over the list, and the kinds of request it can be narrowed to. */
export function SearchAndKinds({ conditions, onChange, onStart }: SearchAndKindsProps) {
  const { t } = useI18n()
  const text = t.inboxPage
  return (
    <>
      <div className="inbox-search">
        <Icon name="search" />
        <Input type="search" value={conditions.query} placeholder={text.searchHint} aria-label={text.search} autoComplete="off" onChange={(event) => onChange({ ...conditions, query: event.target.value })} />
      </div>
      <div className="inbox-tools">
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
          {/* A button shows its kind in a word; its name says the kind whole, apart from the button that replies. */}
          {LIST_KINDS.map((kind) => (
            <ToggleGroupItem key={kind} value={kind} aria-label={text.kinds[kind]}>
              <Icon name={KIND_ICONS[kind]} />
              {text.chips[kind]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        {onStart === undefined ? null : <RunStart onStart={onStart} />}
      </div>
    </>
  )
}
