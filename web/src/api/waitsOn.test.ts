import { describe, expect, it } from 'vitest'
import { waitOf } from './waitsOn'

const since = '2026-11-29T12:04:30Z'

describe('what a message waits for', () => {
  it('is the part the node names, and since when', () => {
    for (const part of ['teamNode', 'agent']) expect(waitOf({ part, since })).toEqual({ part, since })
  })

  it('is left out for what a client cannot say: a part it does not know, a time that is none, no answer of that shape', () => {
    const given = [undefined, null, 'agent', [], {}, { part: 'agent' }, { since }, { part: 'unknown', since }, { part: 'satellite', since }, { part: 'agent', since: 'soon' }, { part: 'agent', since: 5 }]
    for (const value of given) expect(waitOf(value), JSON.stringify(value)).toBeUndefined()
  })
})
