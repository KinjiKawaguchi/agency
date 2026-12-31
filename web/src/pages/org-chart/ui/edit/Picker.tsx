import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { IconName } from '@/icons/names'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { PlainInput } from '@/shared/ui/plain-input'
import { printable } from '@/shared/printable'
import { canMove, move, useDraft, type Moving } from './localDraft'
import '@/i18n/areas/chartEdit'
import '@/i18n/areas/orgUnits'

export type Close = () => void

/** A menu opens on the side of its button with room to type. Escape and a press outside use the native popover. */
function Menu({ label, at, close, children }: { label: string; at: DOMRect; close: Close; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const above = at.bottom + 320 > innerHeight && at.top > innerHeight - at.bottom
  const top = above ? innerHeight - at.top + 8 : at.bottom + 8
  const place: CSSProperties = {
    left: Math.max(8, Math.min(innerWidth - 328, at.right - 320)),
    top: above ? 'auto' : top, bottom: above ? top : 'auto', right: 'auto',
    maxHeight: Math.max(100, innerHeight - top - 12),
  }
  useLayoutEffect(() => {
    const el = box.current
    el?.showPopover()
    el?.querySelector<HTMLElement>('input,button')?.focus()
  }, [])
  return (
    <PlainPopover ref={box} aria-label={label} style={place} className="chart-menu"
      onToggle={(event) => { if (event.newState === 'closed') close() }}>
      {children}
    </PlainPopover>
  )
}

interface ToolProps {
  label: string
  icon?: IconName
  item?: Moving
  children: (close: Close) => ReactNode
}

export function Tool({ label, icon, item, children }: ToolProps) {
  const { held } = useDraft()
  const { t } = useI18n()
  const [at, setAt] = useState<DOMRect>()
  const button = useRef<HTMLButtonElement>(null)
  const close = () => { setAt(undefined); button.current?.focus() }
  return <>
    {icon ? <IconButton icon={icon} label={label} aria-haspopup="dialog" aria-expanded={Boolean(at)}
      onClick={(event) => { button.current = event.currentTarget; setAt(event.currentTarget.getBoundingClientRect()) }} /> : (
    <PlainButton ref={button} look="bare" className="chart-grip" aria-label={label}
      title={item ? t.chartEdit.drag : label} aria-haspopup="dialog" aria-expanded={Boolean(at)}
      draggable={Boolean(item)}
      onDragStart={(event) => {
        if (!item) return
        held.current = item
        event.dataTransfer.effectAllowed = 'move'
        event.dataTransfer.setData('text/plain', item.label)
      }}
      onDragEnd={() => { held.current = undefined }}
      onClick={(event) => setAt(event.currentTarget.getBoundingClientRect())}>
      <span className="grip-dots" aria-hidden="true" />
    </PlainButton>)}
    {at && <Menu label={label} at={at} close={close}>{children(close)}</Menu>}
  </>
}

type Option = { id: string; label: string }

export function Pick({ options, title, choose }: { options: readonly Option[]; title: string; choose: (id: string) => void }) {
  // stand-in-ok(device): words typed to narrow the choices
  const [search, setSearch] = useState('')
  const { t } = useI18n()
  const visible = options.filter(({ id, label }) => (label + ' ' + id).toLowerCase().includes(search.trim().toLowerCase()))
  return <>
    <PlainInput autoFocus type="search" placeholder={title} aria-label={title} value={search} onChange={(event) => setSearch(event.target.value)} />
    {visible.length ? visible.map(({ id, label }) => (
      <PlainButton look="row" key={id} onClick={() => choose(id)}><span>{printable(label)}</span><small>{id}</small></PlainButton>
    )) : <p role="status">{t.orgUnits.search.none}</p>}
  </>
}

export function Destination({ item, close }: { item: Moving; close: Close }) {
  const draft = useDraft()
  const { t } = useI18n()
  const { definition } = draft
  return <>
    {canMove(draft, item) && <PlainButton look="row" onClick={() => { if (move(draft, item)) close() }}><Icon name="org" />{printable(definition.label)}</PlainButton>}
    {definition.units && <Pick options={definition.units.filter(({ id }) => canMove(draft, item, id))} title={t.chartEdit.place} choose={(id) => { if (move(draft, item, id)) close() }} />}
  </>
}

export function Grip({ item }: { item: Moving }) {
  const { t } = useI18n()
  return <Tool item={item} label={t.chartEdit.move(item.label)}>
    {(close) => <Destination item={item} close={close} />}
  </Tool>
}
