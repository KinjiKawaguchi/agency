import { useId, useState, type CSSProperties, type ReactNode } from 'react'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import '@/i18n/areas/teamSettings'
import { Icon } from '@/icons/Icon'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { ChoiceTree, type ChoiceUnit } from './ChoiceTree'
import { pickerPosition, validName } from './inputs'
import './choice.css'

export interface Choice {
  id: string
  label: string
  kind?: 'human' | 'agent' | 'node' | 'team'
  place?: string | undefined
  unit?: string | undefined
}

export function Value({ one, isGrouped }: { one: Choice; isGrouped?: boolean }) {
  const { kind, label, place } = one
  return (
    <span className="team-value">
      {kind === 'team' ? <Icon name="org-chart" /> : kind === 'node' ? <Icon name="devices" /> :
        kind && <WhoFace who={{ kind, name: label }} size="xs" />}
      <span>{printable(label)}</span>
      {place && <small className={isGrouped ? 'sr-only' : undefined}>{printable(place)}</small>}
    </span>
  )
}

export function Changed() {
  const { t } = useI18n()
  return <small className="team-changed">{t.teamSettings.changed}</small>
}

interface PickProps {
  title: string
  options: readonly Choice[]
  selected?: string | undefined
  choose?: (one: Choice) => void
  add?: (name: string) => boolean
  create?: 'team' | 'agent'
  taken?: (name: string) => boolean
  search?: boolean
  units?: readonly ChoiceUnit[]
  children?: ReactNode
}


export function Choices({ options, choose, selected, create, add, taken, search, units, close, autoFocus }: Omit<PickProps, 'title' | 'children'> & {
  close?: () => void
  autoFocus?: boolean
}) {
  const { t: { teamSettings: text } } = useI18n()
  const [query, setQuery] = useState('') // stand-in-ok(device): the picker's search or the name being added
  const name = query.trim()
  const team = create === 'team'
  const placeholder = team ? text.teamName : create ? text.searchOrName : text.search
  const shown = options.filter((one) => [one.label, one.place, one.id].some((value) => value?.toLowerCase().includes(name.toLowerCase())))
  const duplicate = taken?.(name)
  const invalid = name !== '' && !validName(name)
  const make = () => {
    if (!duplicate && validName(name) && add?.(name)) {
      setQuery('')
      close?.()
    }
  }
  const row = (one: Choice) => <PlainButton look="row" aria-current={one.id === selected || undefined} onClick={() => { choose?.(one); close?.() }}>
    <Value one={one} isGrouped={units !== undefined} />{one.id === selected && <Icon name="check" />}
  </PlainButton>
  return (
    <>
      {search || create ? <div className="team-seek">{team ? null : <Icon name="search" />}<PlainInput autoFocus={autoFocus} type="search" aria-label={placeholder} placeholder={placeholder} value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (!team || event.key !== 'Enter' || event.nativeEvent.isComposing) return
          event.preventDefault()
          make()
        }} /></div> : null}
      {create && invalid && <p role="alert">{text.invalid}</p>}
      {team && duplicate && <p role="alert">{text.duplicate}</p>}
      {team ? <PlainButton look="primary" className="team-make" disabled={!validName(name) || duplicate} onClick={make}>{text.add}</PlainButton> : <>
        {units ? <ChoiceTree units={units} options={shown} row={row} /> : <ul>{shown.map(one => <li key={one.id}>{row(one)}</li>)}</ul>}
        {create && validName(name) && !duplicate
          ? <PlainButton look="row" onClick={make}><Icon name="add" />{text.newAgent(name)}</PlainButton>
          : shown.length === 0 && <p>{text.noMatches}</p>}
      </>}
    </>
  )
}

/** Keep one picker open at a time. The browser handles Escape and returning focus to the opener. */
export function Pick(props: PickProps) {
  const { title, children } = props
  const id = useId()
  const [style, setStyle] = useState<CSSProperties>()
  const [open, setOpen] = useState(false)
  return (
    <>
      <PlainButton look={children ? 'bare' : 'outline'} className={children ? 'team-select' : 'team-add'}
        aria-label={title} aria-expanded={open} aria-haspopup="dialog" popoverTarget={id}
        onClick={(event) => setStyle(pickerPosition(event.currentTarget.getBoundingClientRect(), true))}>
        {children ? <>{children}<Icon name="open" /></> : <><Icon name="add" />{title}</>}
      </PlainButton>
      <PlainPopover id={id} className="team-picker" aria-label={title} style={style} onToggle={(event) => setOpen(event.newState === 'open')}>
        {open && <Choices {...props} close={() => document.getElementById(id)?.hidePopover()} />}
      </PlainPopover>
    </>
  )
}
