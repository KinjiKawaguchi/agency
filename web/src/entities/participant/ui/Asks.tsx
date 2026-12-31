import { Link, useSearch } from '@tanstack/react-router'
import { requestKey } from '@/api/teams'
import type { awaitedBy } from '@/entities/presence/@x/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { useRequestLink } from '@/shared/lib/requestLink'
import { plainLook } from '@/shared/ui/plain-button'
import '@/shared/ui/theme.css'
import './asks.css'
import '@/i18n/areas/whoCard'

interface AsksProps {
  awaited: Readonly<ReturnType<typeof awaitedBy>>
  /** What is done on the way to the request, as closing the card it stands on. */
  onLeave?: (() => void) | undefined
}

/** The request of theirs that waits for the viewer's answer, with the way to it where it is not the one that is open, and how many more do. */
export function Asks({ awaited, onLeave }: AsksProps) {
  const { t, fmt } = useI18n()
  const text = t.whoCard
  const [first, ...more] = awaited
  const open = useSearch({ strict: false })
  const item = first === undefined ? undefined : requestKey(first.team.view, first.request)
  const link = useRequestLink(item ?? '' /* stand-in-ok(routing): no link without a request */)
  if (first === undefined) return null
  return (
    <div className="who-card-asks">
      <Icon name="inbox" />
      <span>
        <small>{text.waits(fmt.relative(first.request.createdAt, t.time.justNow))}</small>
        <b>{first.request.title}</b>
        {more.length === 0 ? null : <small>{text.moreRequests(more.length)}</small>}
      </span>
      {item === open.item || item === open.request ? null : (
        <Link {...link} className={plainLook('primary')} onClick={onLeave}>
          {text.reply}
        </Link>
      )}
    </div>
  )
}
