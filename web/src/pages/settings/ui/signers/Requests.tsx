import { useEffect, useId, useMemo, useRef, useState, type ReactNode, type RefObject } from 'react'
import type { DeviceList, DeviceRequest } from '@/api/clientApi'
import type { DeviceKey } from '@/device/deviceKey'
import { requestsFromOthers } from '@/device/enrollment'
import { useI18n } from '@/i18n'
import { followed, NO_LINES, pressed, requestKey, type RequestLine, type RequestLines } from '../../model/signers/requestLines'
import { MovingPart, MovingRows } from '../parts/MovingRows'
import { Section } from '../parts/Section'
import { RequestCard } from './RequestCard'
import { useCardInPlace } from './useCardInPlace'
import './requests.css'
import '@/i18n/areas/settingsSigners'

function useRequestLines(deviceKey: DeviceKey, list: DeviceList) {
  const requests = useMemo(() => requestsFromOthers(list, deviceKey.publicKey), [list, deviceKey.publicKey])
  const [known, setKnown] = useState(() => ({ requests, lines: followed(NO_LINES, requests) }))
  const now = known.requests === requests ? known : { requests, lines: followed(known.lines, requests) }
  if (now !== known) setKnown(now)
  const press = (key: string): void => setKnown((one) => ({ ...one, lines: pressed(one.lines, key) }))
  return { requests, lines: now.lines, press }
}

/** After the open one went, the keyboard goes on to the next line. Somebody who is elsewhere on the page stays there. */
function useNextLine({ went, lines }: RequestLines, rows: RefObject<HTMLElement | null>, cards: RefObject<HTMLElement | null>): void {
  const next = went === undefined ? -1 : lines.findIndex((line) => requestKey(line.request) === went.next)
  useEffect(() => {
    const on = document.activeElement
    const isInCard = on === null || on === document.body || cards.current?.contains(on) === true
    if (went !== undefined && isInCard) rows.current?.querySelectorAll('button')[next]?.focus()
  }, [went])
}

interface LineProps {
  line: RequestLine
  isOpen: boolean
  /** The place of the cards. */
  controls: string
  onPress: () => void
}

/** One that asks, by its name and when it asked. The line only opens it: its code, the warnings and the approval are in its card. */
function Line({ line: { request, isGone }, isOpen, controls, onPress }: LineProps) {
  const { t, fmt } = useI18n()
  return (
    <li>
      <button type="button" className="signers-line" aria-expanded={isOpen} aria-controls={controls} aria-disabled={isGone || undefined} onClick={onPress}>
        <span className="signers-line-name">{request.label}</span>
        <span className="signers-line-at">{fmt.relative(request.requestedAt, t.time.justNow)}</span>
        <span className="signers-line-turn" aria-hidden="true" />
      </button>
    </li>
  )
}

interface RequestsProps {
  deviceKey: DeviceKey
  list: DeviceList
  /** What the page has under them. */
  children: ReactNode
}

/** The ones that ask to be added, for this browser to approve: nothing while none does, the card of one alone, and a list of several, whose height does not grow with them. */
export function Requests({ deviceKey, list, children }: RequestsProps) {
  const { t } = useI18n()
  const id = useId()
  const { requests, lines: now, press } = useRequestLines(deviceKey, list)
  const { isList, opened, kept, went, lines } = now
  const rows = useRef<HTMLUListElement>(null)
  const cards = useRef<HTMLDivElement>(null)
  const spare = useRef<HTMLDivElement>(null)
  useCardInPlace(opened, cards, spare)
  useNextLine(now, rows, cards)
  const withCard = useMemo(() => requests.filter((request) => kept.includes(requestKey(request))), [requests, kept])
  const cardOf = (request: DeviceRequest): ReactNode => {
    const key = requestKey(request)
    return (
      <div hidden={key !== opened && key !== went?.key}>
        <RequestCard request={request} deviceKey={deviceKey} list={list} isOpen={key === opened} />
      </div>
    )
  }
  return (
    <>
      <MovingPart isThere={requests.length > 0}>
        <Section title={t.settingsSigners.waiting} icon="clock">
          {isList && lines.length > 0 ? (
            <ul ref={rows} className="signers-lines" aria-label={t.settingsSigners.waiting}>
              {lines.map((line) => {
                const key = requestKey(line.request)
                return <Line key={key} line={line} isOpen={key === opened} controls={id} onPress={() => press(key)} />
              })}
            </ul>
          ) : null}
          <div ref={cards} id={id}>
            <MovingRows className="signers-requests" items={withCard} keyOf={requestKey} isStill={isList}>
              {cardOf}
            </MovingRows>
          </div>
        </Section>
      </MovingPart>
      {children}
      <div ref={spare} />
    </>
  )
}
