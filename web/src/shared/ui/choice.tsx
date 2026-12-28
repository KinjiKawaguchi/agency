import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { useTrial, type LookOf } from '../lib/trials'
import { ToggleGroup, ToggleGroupItem } from './toggle-group'

interface Look {
  group: string
  item: string
  /** What slides to the chosen value; a look without one marks the value itself. */
  mark?: string
}

/** A value is 32 px high and takes a press in 44, as a finger needs. */
const PLAIN = 'relative h-8 rounded-full bg-transparent px-3.5 font-medium text-muted-foreground hover:bg-transparent hover:text-foreground aria-pressed:bg-transparent aria-pressed:text-foreground after:absolute after:inset-x-0 after:-inset-y-1.5'

/** The looks that are on trial (shared/lib/trials.ts). */
const LOOKS: Readonly<Record<LookOf<'choice'>, Look>> = {
  thumb: { group: 'rounded-full bg-muted p-0.5', item: PLAIN, mark: 'top-0.5 h-8 rounded-full bg-thumb' },
  line: { group: 'rounded-none border-b border-border', item: `${PLAIN} h-9 px-4 font-semibold`, mark: '-bottom-px h-0.5 bg-foreground' },
  ink: { group: 'rounded-full border border-input p-px', item: `${PLAIN} aria-pressed:text-primary-foreground aria-pressed:hover:text-primary-foreground`, mark: 'top-px h-8 rounded-full bg-primary' },
  ground: { group: 'gap-1', item: PLAIN, mark: 'top-0 h-8 rounded-full bg-muted' },
  /* Its corners cut what lies outside: the outline of the focus is drawn inside, and a press is taken in its 32 px alone. */
  joined: { group: 'overflow-clip rounded-full border border-input', item: `${PLAIN} rounded-none border-input not-first:border-l focus-visible:-outline-offset-2`, mark: 'top-0 h-8 bg-muted' },
  apart: { group: 'gap-2', item: `${PLAIN} border border-input aria-pressed:border-primary aria-pressed:bg-primary aria-pressed:text-primary-foreground aria-pressed:hover:text-primary-foreground` },
}

interface Place {
  left: number
  width: number
}

/** Where the chosen value stands. It is read again when the group changes its width, as it does with the language and when the font arrives. */
function usePlace(chosen: string, look: string) {
  const group = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<Place>()
  const read = useCallback(() => {
    const item = group.current?.querySelector<HTMLElement>('[aria-pressed=true]')
    if (item) setPlace((now) => (now?.left === item.offsetLeft && now.width === item.offsetWidth ? now : { left: item.offsetLeft, width: item.offsetWidth }))
  }, [])
  useLayoutEffect(read, [read, chosen, look])
  useEffect(() => {
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(read)
    if (group.current) observer?.observe(group.current)
    return () => observer?.disconnect()
  }, [read])
  return { group, place }
}

interface ChoiceProps<Value extends string> {
  /** What is chosen, for a screen reader: the words beside it say the same. */
  label: string
  options: readonly { readonly value: Value; readonly word: ReactNode }[]
  value: Value
  onChange: (value: Value) => void
  disabled?: boolean
  /** Draws it in this look, whichever is in use: for the page where the looks are compared. */
  look?: LookOf<'choice'>
}

/** One of two to four short values, such as the theme. There is always one: a press on the one that is chosen changes nothing. A mark slides to the one that is pressed. */
export function Choice<Value extends string>({ label, options, value, onChange, disabled, look: given }: ChoiceProps<Value>) {
  const { look: inUse } = useTrial('choice')
  const look = given ?? inUse
  const { group, item, mark } = LOOKS[look]
  const { group: ref, place } = usePlace(value, look)
  const choose = (pressed: readonly string[]) => {
    const next = options.find((option) => option.value === pressed[0])
    if (next !== undefined) onChange(next.value)
  }
  return (
    <ToggleGroup ref={ref} aria-label={label} value={[value]} onValueChange={choose} disabled={disabled} className={`relative isolate gap-0 ${group}`}>
      {options.map((option) => (
        <ToggleGroupItem key={option.value} value={option.value} className={item}>
          {option.word}
        </ToggleGroupItem>
      ))}
      {mark !== undefined && place !== undefined && (
        <span
          key={look}
          data-slot="choice-mark"
          aria-hidden="true"
          style={{ width: place.width, translate: place.left }}
          className={`pointer-events-none absolute left-0 -z-10 transition-[translate,width] duration-(--time-change) ease-(--ease-move) group-data-disabled/toggle-group:opacity-50 motion-reduce:transition-none ${mark}`}
        />
      )}
    </ToggleGroup>
  )
}
