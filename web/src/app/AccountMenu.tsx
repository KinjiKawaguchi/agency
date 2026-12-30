import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from 'react'
import type { Funding, UsageWindow } from '../api/clientApi'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { readAgain } from '../reading/readAgain'
import { errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Fold } from '../shared/ui/fold'
import { Popover } from '../shared/ui/popover'
import { ReadFailed } from '../shared/ui/read-failed'
import { Loading, Skeleton } from '../shared/Skeleton'
import { useSignOut } from '../signout/useSignOut'
import { inOrder } from './limits'
import '../i18n/areas/accountMenu'
import '../i18n/areas/claim'
import '../shared/ui/theme.css'
import './accountMenu.css'

/** Weekly first: it is the one that decides how much work fits. */
const ORDER: ReadonlyArray<UsageWindow['name']> = ['sevenDay', 'fiveHour']

/** A reset in the next 24 hours needs only the local time, including nonzero minutes. */
function WindowTime({ at, label, showMinutes = false }: { at: string; label: (when: string) => string; showMinutes?: boolean }) {
  const { locale, fmt } = useI18n()
  if (!fmt.isTime(at)) return <span>{label(fmt.dateTime(at))}</span>
  const moment = Date.parse(at)
  const until = moment - Date.now()
  const withinDay = until >= 0 && until < 86_400_000
  const clock = { hour: 'numeric', minute: showMinutes && new Date(moment).getMinutes() !== 0 ? '2-digit' : undefined } as const
  const options: Intl.DateTimeFormatOptions = withinDay ? clock : { month: 'short', day: 'numeric', ...clock }
  return <time dateTime={at} title={fmt.dateTime(at)}>{label(new Intl.DateTimeFormat(locale, options).format(moment))}</time>
}

/** One window: how much of it is used, when it runs out if that is before its reset, and when it resets. Every number is the node's. */
function Window({ reading }: { reading: UsageWindow }) {
  const { t, fmt } = useI18n()
  const text = t.accountMenu
  // The reading is from before the reset, so it says nothing of the window that runs now.
  if (Date.parse(reading.resetsAt) <= Date.now()) return <p className="account-quiet">{text.stale(text.windows[reading.name])}</p>
  const percent = fmt.percent(reading.utilization)
  const fullAt = reading.forecast?.fullAt
  return (
    <div className="account-window" data-short={fullAt !== undefined || reading.utilization >= 100 || undefined}>
      <span aria-hidden="true">{text.windows[reading.name]}</span>
      <span className="account-meter" role="img" aria-label={text.used(text.windows[reading.name], percent)}>
        <span style={{ width: `${Math.min(100, reading.utilization)}%` }} />
      </span>
      <span className="account-percent" aria-hidden="true">
        {percent}
      </span>
      <span className="account-when">
        {fullAt === undefined ? null : <span className="account-short"><WindowTime at={fullAt} label={text.runsOut} /></span>}
        <WindowTime at={reading.resetsAt} label={text.resets} showMinutes />
      </span>
    </div>
  )
}

function Plan({ source }: { source: Funding }) {
  const { t } = useI18n()
  const windows = ORDER.flatMap((name) => source.windows.filter((one) => one.name === name))
  return (
    <div className="account-plan">
      <h3>{source.label}</h3>
      {windows.length === 0 ? <p className="account-quiet">{t.accountMenu.unread}</p> : windows.map((reading) => <Window key={reading.name} reading={reading} />)}
    </div>
  )
}

/** What needs a look comes first, and the rest is behind a press. */
function Plans({ sources }: { sources: readonly Funding[] }) {
  const { t, fmt } = useI18n()
  const [isWhole, setWhole] = useState(false)
  const { first, rest } = inOrder(sources, Date.now())
  const plans = (some: readonly Funding[]) => some.map((source) => <Plan key={source.id} source={source} />)
  return (
    <>
      {plans(first)}
      {rest.length === 0 ? null : (
        <>
          <Fold isOpen={isWhole}>{plans(rest)}</Fold>
          <button type="button" className="account-rest" aria-expanded={isWhole} onClick={() => setWhole(!isWhole)}>
            {isWhole ? t.accountMenu.fold : t.accountMenu.more(fmt.integer(rest.length))}
          </button>
        </>
      )}
    </>
  )
}

/** The subscriptions of the home node: nothing for a viewer the node gives none (a member it hosts). */
function Limits() {
  const { t } = useI18n()
  const me = useRead(meQuery(useApi()))
  const queries = useQueryClient()
  if (me.status === 'complete' && me.value.funding.length === 0) return null
  return (
    <section className="account-limits">
      <h2>
        <Icon name="quota" />
        {t.accountMenu.limits}
      </h2>
      {me.status === 'complete' ? (
        <Plans sources={me.value.funding} />
      ) : me.status === 'unreadable' ? (
        <ReadFailed error={errorOf(me.failures)} onRetry={() => void readAgain(queries, ['me'])} refused={t.accountMenu.readRefused} />
      ) : (
        <Loading quiet>
          <div className="account-waiting">
            <Skeleton />
            <Skeleton />
            <Skeleton />
          </div>
        </Loading>
      )}
    </section>
  )
}

/** Where the node says a person signs out; nothing where it says there is none. */
function SignOut() {
  const { t } = useI18n()
  const place = useSignOut(true)
  if (place.status === 'unknown') return <Skeleton kind="short" />
  return place.status === 'none' ? null : (
    <a className="account-leave" href={place.href}>
      <Icon name="leave" />
      {t.claim.signOut}
    </a>
  )
}

interface AccountMenuProps {
  id: string
  /** The person's name, as the node gives it. */
  label: string
  /** What the menu opens under; without it, it stands over the foot of the main menu. */
  under?: RefObject<HTMLElement | null> | undefined
}

/** What opens from the person's own name: how much of each subscription is used, and the way out. It is loaded by the first press, so it opens as it comes. */
export default function AccountMenu({ id, label, under }: AccountMenuProps): ReactNode {
  const menu = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<CSSProperties>()
  // It stays in the page while it is closed: at each opening the limits are drawn anew, by the time it is then.
  // stand-in-ok(index): counts the openings of this menu, nothing the node says
  const [openings, setOpenings] = useState(0)
  // It goes with what it opens under as the page scrolls, and is no higher than what is left of the screen below that.
  const stand = useCallback(() => {
    const at = under?.current?.getBoundingClientRect()
    if (at === undefined) return
    const below = at.bottom + 6
    setPlace({
      top: below + window.scrollY,
      '--under': `${below}px`,
    } as CSSProperties)
  }, [under])
  useEffect(() => {
    if (under === undefined) return
    window.addEventListener('resize', stand)
    return () => window.removeEventListener('resize', stand)
  }, [under, stand])
  const comes = () => {
    stand()
    setOpenings((count) => count + 1)
  }
  useEffect(() => menu.current?.showPopover(), [])
  return (
    <Popover ref={menu} id={id} className="account-menu" aria-label={label} data-under={under === undefined ? undefined : ''} style={place} onBeforeToggle={(event) => event.newState === 'open' && comes()}>
      <Limits key={openings} />
      <SignOut />
    </Popover>
  )
}
