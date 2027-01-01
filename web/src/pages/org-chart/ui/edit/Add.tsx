import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PartAbout } from '@/shared/PartAbout'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import { AlertMark } from '@/shared/ui/alert-mark'
import { printable } from '@/shared/printable'
import { entriesOf } from '../../model/draft'
import { Choices as HeadChoices, type Choice } from '../settings/draft/Choice'
import { Destination, Tool, type Close } from './Picker'
import { useSettings } from '../tree/Editable'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartEdit'
import '@/i18n/areas/orgUnits'

type Kind = 'team' | 'agent' | 'seat' | 'head'
type Target = { name: string; unit?: string }
type Seat = { id: string; label: string; unit?: string }

function AddHead({ unit, close }: { unit: string; close: Close }) {
  const { definition, put } = useDraft()
  const units = entriesOf(definition.units)
  const person = (one: { id: string; label: string; unit?: string }, kind: 'human' | 'agent'): Choice => ({
    ...one, kind, place: units.find((team) => team.id === one.unit)?.label,
  })
  const options = [
    ...definition.people.filter((one) => one.kind !== 'node').map((one) => person(one, 'human')),
    ...entriesOf(definition.agents).map((one) => person(one, 'agent')),
  ]
  const selected = units.find((one) => one.id === unit)?.head
  return <HeadChoices options={options} units={units} selected={selected} search autoFocus
    choose={(one) => { if (put({ kind: 'setHead', id: unit, head: one.id })) close() }} />
}

function Runtime() {
  const { t } = useI18n()
  const words = t.chartEdit
  return <dl>{[words.product, words.model, words.effort, words.brief].map((name) => (
    <div key={name}><dt>{name}</dt><dd>{words.unset}</dd></div>
  ))}</dl>
}

type NamedProps = { unit: string | undefined; kind: Exclude<Kind, 'head'>; close: Close; seat?: Seat }

function Named({ unit, kind, close, seat }: NamedProps) {
  const { definition, idFor, put } = useDraft()
  const { t } = useI18n()
  const w = t.chartEdit
  const [text, setText] = useState(seat ? seat.label : '')
  // stand-in-ok(device): job of an agent in the new entry form
  const [job, setJob] = useState('')
  const label = text.trim()
  const duplicate = kind === 'team' ? definition.units?.some((one) => one.label === label || one.id === label)
    : (kind === 'seat' ? definition.seats : definition.agents)?.some((one) => one.unit === unit && one.id !== seat?.id && one.label === label)
  const invalid = [text, job].some((value) => printable(value) !== value || [...value].length > 80)
  const problem = invalid ? w.invalid : duplicate ? (kind === 'team' ? w.takenTeam : w.takenMember) : undefined
  const blocked = Boolean(problem || !label || label === seat?.label)
  const add = () => {
    if (seat) return put({ kind: 'renameSeat', id: seat.id, label })
    const id = idFor(kind === 'seat' ? 'place' : kind, label)
    if (kind === 'team') return put({ kind: 'addTeam', id, label, ...(unit === undefined ? {} : { parent: unit }) })
    if (unit === undefined) return false
    if (kind === 'seat') return put({ kind: 'addSeat', id, label, unit })
    return put({ kind: 'addAgent', id, label, unit, ...(job.trim() ? { job: job.trim() } : {}) })
  }
  return (
    <form onSubmit={(event) => { event.preventDefault(); if (!blocked && add()) close() }}>
      {kind === 'seat' && !seat && <div className="chart-form-head"><b>{w.seat}</b><PartAbout title={w.seat}>{w.seatHint}</PartAbout></div>}
      <label><span className="chart-required">{kind === 'team' ? w.teamName : kind === 'agent' ? w.name : w.seatName}</span>
        <PlainInput autoFocus required value={text} onChange={(event) => setText(event.target.value)} />
      </label>
      {kind === 'agent' && <>
        <label>{w.job}<PlainInput value={job} placeholder={w.jobHint} onChange={(event) => setJob(event.target.value)} /></label>
        <Runtime />
      </>}
      {problem && <p role="alert" className="chart-problem"><AlertMark />{problem}</p>}
      <PlainButton look="primary" type="submit" disabled={blocked}>{seat ? w.change : w.add}</PlainButton>
    </form>
  )
}

function Choices({ unit, close }: { unit: string; close: Close }) {
  const { t } = useI18n()
  const [kind, choose] = useState<Kind>()
  const w = t.chartEdit
  if (kind === 'head') return <AddHead unit={unit} close={close} />
  if (kind) return <Named unit={unit} kind={kind} close={close} />
  return <>
    <PlainButton look="row" onClick={() => choose('team')}><Icon name="org-chart" />{w.team}</PlainButton>
    <PlainButton look="row" onClick={() => choose('agent')}><Icon name="agent" />{w.agent}</PlainButton>
    <PlainButton look="row" onClick={() => choose('seat')}><Icon name="person-add" />{w.seat}</PlainButton>
    <PlainButton look="row" onClick={() => choose('head')}><Icon name="head" /><span>{w.head}<small>{w.also}</small></span></PlainButton>
  </>
}

export function Add({ name, unit }: Target) {
  const { t } = useI18n()
  return <Tool label={t.chartEdit.addTo(name)} icon="add">
    {(close) => unit === undefined ? <Named unit={unit} kind="team" close={close} /> : <Choices unit={unit} close={close} />}
  </Tool>
}

export function Rename({ seat }: { seat: Seat }) {
  const { t } = useI18n()
  return <Tool label={t.chartEdit.rename(seat.label)} icon="edit">
    {(close) => <Named unit={seat.unit} kind="seat" close={close} seat={seat} />}
  </Tool>
}

function EditTeam({ unit, name, close }: { unit: string; name: string; close: Close }) {
  const { org, shape } = useDraft().base.definition
  const editing = useSettings(org, shape)
  const [action, select] = useState<'head' | 'move'>()
  const { t } = useI18n()
  if (action === 'head') return <AddHead unit={unit} close={close} />
  if (action === 'move') return <Destination item={{ id: unit, label: name, kind: 'team' }} close={close} />
  return <>
    {editing && <PlainButton look="row" onClick={() => { close(); editing.choose(org, unit) }}><Icon name="settings" />{t.orgUnits.page.settings(name)}</PlainButton>}
    <PlainButton look="row" onClick={() => select('move')}><Icon name="org-chart" />{t.chartEdit.place}</PlainButton>
    <PlainButton look="row" onClick={() => select('head')}><Icon name="head" />{t.chartEdit.head}</PlainButton>
  </>
}

/** The quick changes and the full settings share the same pending edits. */
export function TeamTools({ unit, name }: { unit: string; name: string }) {
  const { t } = useI18n()
  return <Tool label={t.chartEdit.teamChanges(name)} icon="settings">
    {(close) => <EditTeam unit={unit} name={name} close={close} />}
  </Tool>
}
