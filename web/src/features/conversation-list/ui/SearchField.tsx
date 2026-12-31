import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainInput } from '@/shared/ui/plain-input'
import { SEARCH_MOST_CHARACTERS } from '../model/useNodeSearch'
import '@/i18n/areas/talk'

/** The search, always open, which stays at the top of the list. Where the node searches the messages too, the field says so and takes no more than the node does. */
export function SearchField({ value, onChange, isNodeSearch }: { value: string; onChange: (value: string) => void; isNodeSearch: boolean }) {
  const { t } = useI18n()
  const words = t.talk.head
  return (
    <div className="talk-seek">
      <Icon name="search" />
      <PlainInput
        className="talk-search"
        type="search"
        aria-label={isNodeSearch ? words.searchLabelNode : words.searchLabel}
        placeholder={isNodeSearch ? words.searchHintNode : words.searchHint}
        {...(isNodeSearch ? { maxLength: SEARCH_MOST_CHARACTERS } : {})}
        autoComplete="off"
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  )
}
