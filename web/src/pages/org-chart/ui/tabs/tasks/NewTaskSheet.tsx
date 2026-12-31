import { useEffect, useRef, useState } from 'react'
import { useI18n } from '@/i18n'
import { NEW_TICKET_PRIORITIES, TITLE_MOST, titleProblem, type NewTicketPriority } from './createTicket'
import { useCreateTicket } from './useCreateTicket'
import { failureOfSigning } from './failureOfSigning'
import { useToast } from '@/shared/Toasts'
import { NativeSelect, NativeSelectOption } from '@/shared/ui/native-select'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import { priorityWord } from '@/entities/task'
import type { Creatable } from './taskModel'
import '@/i18n/areas/unitTasks'

interface SheetProps {
  /** The teams a ticket can be made for, with the places the node gave (`creatableOf`). */
  creatable: readonly Creatable[]
  /** The org the unit is in. */
  org: string
  /** The name of an org team as the unit shows it. */
  teamName: (team: string) => string
  /** The sheet is closed, whatever came of it. */
  onClose: () => void
}

/**
 * Asks for a new task: its title (required, at most 200 characters, counted as the node counts them), the project it goes under (the projects of the team that gave a place, and "no
 * project" where the team gave one), a priority if the owner wants one, and the team when the unit has more than one. The sheet is modal: it opens a sheet from the bottom of a
 * phone and a box in the middle of a wide screen, focus goes into it and back to what opened it, Tab goes round it, and Escape closes it.
 */
export function NewTaskSheet({ creatable, org, teamName, onClose }: SheetProps) {
  const { t, fmt } = useI18n()
  // The ticket is kept as a decision to send, and the sheet closes at once: what could not be sent is told where decisions are.
  const { create: onCreate } = useCreateTicket()
  const toast = useToast()
  const text = t.unitTasks.newTask
  const sheet = useRef<HTMLFormElement>(null)
  const opener = useRef<Element | null>(document.activeElement)
  // stand-in-ok(device): the first team that gave a place; the owner changes it
  const [team, setTeam] = useState(creatable[0]?.team ?? '')
  // stand-in-ok(device): the first place of the team; the owner changes it
  const [place, setPlace] = useState(0)
  // stand-in-ok(device): what the owner has typed so far
  const [typed, setTyped] = useState('')
  // stand-in-ok(device): no priority until the owner picks one
  const [priority, setPriority] = useState<NewTicketPriority | ''>('')
  const [isSending, setIsSending] = useState(false)
  // stand-in-ok(routing): the places of the chosen team; the sheet is offered only for teams that gave some.
  const places = creatable.find((one) => one.team === team)?.places ?? []
  const chosen = places[place]
  const problem = titleProblem(typed)
  const length = [...typed.trim()].length
  useEffect(() => {
    sheet.current?.querySelector<HTMLElement>('[data-autofocus]')?.focus()
    const back = opener.current
    return () => {
      if (back instanceof HTMLElement) back.focus()
    }
  }, [])
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        onClose()
        return
      }
      if (event.key !== 'Tab') return
      const controls = [...(sheet.current?.querySelectorAll<HTMLElement>('input:not([disabled]), textarea:not([disabled]), button:not([disabled]), select:not([disabled])') ?? [] /* stand-in-ok(routing): the controls to go round; none when the sheet is not there */)]
      const first = controls[0]
      const last = controls.at(-1)
      if (first === undefined || last === undefined) return
      if (!sheet.current?.contains(document.activeElement) || (event.shiftKey && document.activeElement === first)) {
        event.preventDefault()
        last.focus()
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault()
        first.focus()
      }
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [onClose])

  const create = async (): Promise<void> => {
    if (problem !== undefined || chosen === undefined || isSending) return
    setIsSending(true)
    try {
      const picked = priority === '' ? undefined : { choice: priority, label: t.unitTasks.priorities[priorityWord(priority)] }
      await onCreate({ scope: { org, team }, place: chosen.place, title: typed, ...(picked === undefined ? {} : { priority: picked }) })
      onClose()
    } catch (failure) {
      // A title that could not be kept (this device cannot sign, the sign-in is gone) is told by a toast; what was typed stays in the sheet.
      toast(failureOfSigning(t, failure), 'error')
      setIsSending(false)
    }
  }

  return (
    <div className="ut-sheet-wrap" onMouseDown={(event) => (event.target === event.currentTarget ? onClose() : undefined)}>
      <form
        className="ut-sheet"
        role="dialog"
        aria-modal="true"
        aria-label={text.open}
        ref={sheet}
        onSubmit={(event) => {
          event.preventDefault()
          void create()
        }}
      >
        <h2>{text.open}</h2>
        {creatable.length > 1 ? (
          <label>
            <span>{text.team}</span>
            <NativeSelect
              value={team}
              onChange={(event) => {
                setTeam(event.target.value)
                setPlace(0)
              }}
            >
              {creatable.map((one) => (
                <NativeSelectOption key={one.team} value={one.team}>{teamName(one.team)}</NativeSelectOption>
              ))}
            </NativeSelect>
          </label>
        ) : null}
        <div className="ut-field">
          <label>
            <span>{text.title}</span>
            <PlainInput data-autofocus type="text" value={typed} aria-invalid={problem === 'long' || problem === 'hidden'} aria-describedby="ut-count" onChange={(event) => setTyped(event.target.value)} />
          </label>
          <span id="ut-count" className={`ut-count${problem === 'long' ? ' is-over' : ''}`}>{text.count(fmt.integer(length), fmt.integer(TITLE_MOST))}</span>
        </div>
        {problem === 'long' ? <p className="ut-problem" role="alert">{text.tooLong(fmt.integer(TITLE_MOST))}</p> : null}
        {problem === 'hidden' ? <p className="ut-problem" role="alert">{text.hidden}</p> : null}
        <label>
          <span>{text.project}</span>
          <NativeSelect value={place} onChange={(event) => setPlace(Number(event.target.value))}>
            {places.map((one, index) => (
              <NativeSelectOption key={one.place} value={index}>{one.project?.title ?? text.noProject}</NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        <label>
          <span>{text.priority}</span>
          <NativeSelect value={priority} onChange={(event) => setPriority(event.target.value as NewTicketPriority | '')}>
            <NativeSelectOption value="">{text.noPriority}</NativeSelectOption>
            {NEW_TICKET_PRIORITIES.map((one) => (
              <NativeSelectOption key={one} value={one}>{t.unitTasks.priorities[one]}</NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        <div className="ut-sheet-actions">
          <PlainButton look="outlineLarge" onClick={onClose}>{text.cancel}</PlainButton>
          <PlainButton type="submit" look="primaryLarge" disabled={problem !== undefined || isSending}>{text.create}</PlainButton>
        </div>
      </form>
    </div>
  )
}
