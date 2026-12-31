import '@/i18n/areas/openRequest'
import { Link } from '@tanstack/react-router'
import { canDecide, openItems, type DeskItem } from '@/entities/request/@x/request-link'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { onDemand } from '@/shared/lib/loading'
import { useRequestLink } from '@/shared/lib/requestLink'
import { HoverCard } from '@/shared/ui/hover-card'
import { useTeams } from '@/entities/team/@x/request-link'
import './requestLine.css'

const preview = onDemand(() => import('./Preview').then((module) => module.Preview))

/** Only what the current viewer can read. The team supplies both a request's identity and who can answer. */
export function useOpenRequests() {
  return openItems(useTeams().teams)
}

/** A task or a timeline step names a request. Resting on it previews the question without opening a decision. */
export function RequestLine({ item }: { item: DeskItem }) {
  const { t } = useI18n()
  const link = useRequestLink(item.key)
  const words = t.openRequest
  return (
    <span data-hover-card-name="" className="request-line-anchor">
      <HoverCard card={preview} failed={null} content={(Preview, stand) => <Preview item={item} stand={stand} />}>
        <Link className="request-line-link" {...link}>
          <Icon name="inbox" />
          <b>{item.request.title}</b>
          <small>{canDecide(item) ? words.waiting : words.waitsForOther}</small>
        </Link>
      </HoverCard>
    </span>
  )
}
