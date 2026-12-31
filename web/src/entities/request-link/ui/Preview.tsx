import '@/i18n/areas/openRequest'
import '@/i18n/areas/requestParts'
import { Link } from '@tanstack/react-router'
import { canDecide, type DeskItem } from '@/entities/request/@x/request-link'
import { useI18n } from '@/i18n'
import { useRequestLink } from '@/shared/lib/requestLink'
import { printable } from '@/shared/printable'
import type { HoverCardStand } from '@/shared/ui/hover-card'
import { HoverCardContent } from '@/shared/ui/hover-card-content'
import { plainLook } from '@/shared/ui/plain-button'

export function Preview({ item, stand }: { item: DeskItem; stand: HoverCardStand }) {
  const { t, fmt } = useI18n()
  const link = useRequestLink(item.key)
  const { request, drafter, view } = item
  const when = fmt.isTime(request.createdAt) ? fmt.relative(request.createdAt, t.time.justNow) : t.time.unknown
  return (
    <HoverCardContent label={request.title} stand={stand} side="bottom">
      <div className="request-preview">
        <b>{request.title}</b>
        <small>{drafter?.label ?? printable(request.from)} · {view.label} · {when}</small>
        {request.context === '' ? null : <p>{request.context.split(/\n\s*\n/)[0]}</p>}
        {request.options.length === 0 ? null : (
          <ul>
            {request.options.map((one) => <li key={one.key}>{one.text}{one.isRecommended ? <em>{t.requestParts.recommended}</em> : null}</li>)}
          </ul>
        )}
        <Link className={plainLook('primary')} {...link} onClick={stand.onClose}>
          {!canDecide(item) ? t.openRequest.request : request.options.length === 0 ? t.desk.inbox.box.reply : t.openRequest.choose}
        </Link>
      </div>
    </HoverCardContent>
  )
}
