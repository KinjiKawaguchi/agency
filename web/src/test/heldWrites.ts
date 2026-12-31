import { act } from '@testing-library/react'
import { createApiClient, type ApiClient } from '../api/client'
import type { MockNode } from '../mock/node'

/** How a write that is held back ends: the node takes it, refuses it, is not reached, or takes it while its answer is lost on the way. */
export type WriteEnding = 'taken' | 'refused' | 'unreached' | 'answerLost'

export const REFUSED_WITH = 'It was answered meanwhile.'

export interface HeldWrites {
  client: ApiClient
  /** The writes that were sent, by their method and the last part of their path, in the order they came. */
  sent: () => readonly string[]
  /** Ends the oldest write that is held back. */
  end: (how: WriteEnding) => Promise<void>
  /** From now on a reading of a team is answered with what the node says as it is asked, and reaches the page only when it is let go. */
  holdReadings: () => void
  /** From now on every reading of a team fails, and the page keeps what it read before. */
  failReadings: () => void
  /** Lets the readings go that are held back, and every later one. */
  letReadingsGo: () => Promise<void>
}

const WRITES = /\/(hold|envelopes)$/
const READING = /\/view$/

/** A client for a mock node that holds back every write to a request until the test ends it, as a slow line does, and the readings of the teams when asked to. */
export function heldWrites(node: MockNode): HeldWrites {
  let sent: readonly string[] = []
  let writes: ReadonlyArray<(how: WriteEnding) => void> = []
  let readings: ReadonlyArray<() => void> | undefined
  let isFailing = false
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (isFailing && READING.test(path)) return Response.json({ error: 'The board has not been read yet.' }, { status: 503 })
    if (request.method === 'GET' && READING.test(path) && readings !== undefined) {
      const answer = await node.handle(request)
      await new Promise<void>((resolve) => {
        if (readings === undefined) resolve()
        else readings = [...readings, resolve]
      })
      return answer
    }
    if (request.method === 'GET' || !WRITES.test(path)) return node.handle(request)
    sent = [...sent, `${request.method} ${path.split('/').at(-1)}`]
    const how = await new Promise<WriteEnding>((resolve) => (writes = [...writes, resolve]))
    if (how === 'unreached') throw new TypeError('Failed to fetch')
    if (how === 'refused') return Response.json({ error: REFUSED_WITH }, { status: 409 })
    const answer = await node.handle(request)
    if (how === 'answerLost') throw new TypeError('Failed to fetch')
    return answer
  })
  /** What follows an answer is read and drawn. */
  const settled = () => act(() => new Promise((resolve) => setTimeout(resolve, 20)))
  return {
    client,
    sent: () => sent,
    end: async (how) => {
      const [first, ...rest] = writes
      if (first === undefined) throw new Error('No write is held back.')
      writes = rest
      first(how)
      await settled()
    },
    holdReadings: () => void (readings = []),
    failReadings: () => void (isFailing = true),
    letReadingsGo: async () => {
      const waiting = readings
      readings = undefined
      // stand-in-ok(index): nothing is let go when no reading was held back
      for (const go of waiting ?? []) go()
      await settled()
    },
  }
}
