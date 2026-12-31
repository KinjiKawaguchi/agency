import { useId, useState, type CSSProperties, type MouseEvent } from 'react'
import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { useFollowFocus } from './useFollowFocus'
import { useHold, type PuttingOff } from './useHold'
import '@/i18n/areas/putOff'
import './putOff.css'

/** The menu's own files: they come as its button is pointed at, focused or pressed. */
const putOffMenu = onDemand(async () => (await import('./PutOffMenu')).PutOffMenu)
const warm = (): void => void putOffMenu.load().catch(() => undefined)

/** How wide the menu is, how far it stands from its button, and from the edges of the window, and the room it needs under the button, in px. */
const WIDTH = 240
const GAP = 8
const EDGE = 8
const ROOM = 220

/** Where the menu stands in the window: under its button, or over it where there is no room below, their right edges in line, and never past an edge. */
export function placeBy(button: Pick<DOMRect, 'right' | 'top' | 'bottom'>, page: { width: number; height: number }): CSSProperties {
  const left = Math.max(EDGE, Math.min(button.right - WIDTH, page.width - WIDTH - EDGE))
  const isUnder = button.bottom + GAP + ROOM <= page.height || button.top < page.height - button.bottom
  return { inset: isUnder ? `${button.bottom + GAP}px auto auto ${left}px` : `auto auto ${page.height - button.top + GAP}px ${left}px` }
}

export interface PutOffProps {
  item: DeskItem
  /** In the head of the open request, on its row in the list, or at the foot of the one that is gone through. */
  look: 'head' | 'row' | 'dock'
  /** Told at the press: until when, and what is asked of the node, which can be taken back. */
  onPutOff?: ((until: Date | undefined, asked: PuttingOff) => void) | undefined
  /** It comes back in the place of the control that took the request back: it has the focus where nothing else does. */
  isFollowing?: boolean
}

/** The card of the next request of the list, or else of the one before, which the focus goes to as the row it is on leaves. */
const cardBeside = (row: Element | null | undefined): HTMLElement | null | undefined => (row?.nextElementSibling ?? row?.previousElementSibling)?.querySelector<HTMLElement>('[role=option]')

export function PutOffButton({ item, look, onPutOff, isFollowing = false }: PutOffProps) {
  const { t } = useI18n()
  const id = useId()
  const { putOff } = useHold(item)
  const button = useFollowFocus(isFollowing)
  const [place, setPlace] = useState<CSSProperties>()
  const [isOpen, setOpen] = useState(false)
  const press = (event: MouseEvent<HTMLButtonElement>): void => setPlace(placeBy(event.currentTarget.getBoundingClientRect(), { width: document.documentElement.clientWidth, height: window.innerHeight }))
  const close = (): void => document.getElementById(id)?.hidePopover()
  const choose = (until: Date | undefined): void => {
    close()
    if (look === 'row') cardBeside(button.current?.closest('.inbox-request-row'))?.focus({ preventScroll: true })
    const asked = putOff(until)
    if (asked !== undefined) onPutOff?.(until, asked)
  }
  const opens = { 'aria-haspopup': 'dialog', 'aria-expanded': isOpen, popoverTarget: id, ref: button, onPointerEnter: warm, onFocus: warm, onClick: press } as const
  return (
    <>
      {look === 'dock' ? (
        <PlainButton look="ghost" className="dock-later" {...opens}>
          <Icon name="clock" />
          {t.putOff.button}
        </PlainButton>
      ) : (
        <IconButton icon="clock" label={look === 'row' ? t.putOff.row(item.request.title) : t.putOff.button} className={look === 'head' ? 'request-icon' : 'put-off-row'} {...opens} />
      )}
      <PlainPopover id={id} className="put-off-menu" style={place} aria-label={t.putOff.menu} onToggle={(event) => setOpen(event.newState === 'open')}>
        {isOpen ? (
          <OnDemandPart source={putOffMenu} shape={<MenuShape />}>
            {(PutOffMenu) => (
              <PutOffMenu
                onChoose={choose}
              />
            )}
          </OnDemandPart>
        ) : null}
      </PlainPopover>
    </>
  )
}

const MenuShape = () => (
  <Loading>
    <div className="put-off-shape">
      <Skeleton />
      <Skeleton />
      <Skeleton />
      <Skeleton kind="short" />
    </div>
  </Loading>
)
