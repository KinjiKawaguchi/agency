import { describe, expect, it } from 'vitest'
import { MalformedAnswer } from './malformedAnswer'
import { anything, count, dict, flag, list, maybe, obj, partOf, reading, tagged, text, word } from './shape'

/** The place the check names when the value is refused, or `undefined` when it is taken. */
function refusedAt(shape: { check: (value: unknown, at: string) => void }, value: unknown, at = 'x'): string | undefined {
  try {
    shape.check(value, at)
    return undefined
  } catch (error) {
    if (!(error instanceof MalformedAnswer)) throw error
    return error.message
  }
}

describe('the shapes of a field', () => {
  it('takes text, a finite number, a flag, and nothing else for each', () => {
    expect(refusedAt(text, 'a')).toBeUndefined()
    expect(refusedAt(text, '')).toBeUndefined()
    for (const other of [1, null, true, [], {}, undefined]) expect(refusedAt(text, other)).toBe('The node’s answer has a bad x.')
    expect(refusedAt(count, 0)).toBeUndefined()
    expect(refusedAt(count, -1.5)).toBeUndefined()
    for (const other of ['1', null, Infinity, -Infinity, NaN, [], {}, undefined]) expect(refusedAt(count, other)).toBeDefined()
    expect(refusedAt(flag, false)).toBeUndefined()
    for (const other of [0, 'true', null, undefined]) expect(refusedAt(flag, other)).toBeDefined()
  })

  it('takes any word of a closed set as text, and anything for anything', () => {
    expect(refusedAt(word(), 'a word the page has not heard of')).toBeUndefined()
    expect(refusedAt(word(), 3)).toBeDefined()
    for (const value of [null, 1, 'a', [], {}]) expect(refusedAt(anything(), value)).toBeUndefined()
  })

  it('takes a list whose every item has the shape, and names the list for a bad item', () => {
    expect(refusedAt(list(text), [])).toBeUndefined()
    expect(refusedAt(list(text), ['a', 'b'])).toBeUndefined()
    expect(refusedAt(list(text), ['a', 1])).toBe('The node’s answer has a bad x.')
    for (const other of [{}, 'a', null, undefined, { length: 0 }]) expect(refusedAt(list(text), other)).toBeDefined()
  })

  it('takes an object whose every value has the shape', () => {
    expect(refusedAt(dict(count), {})).toBeUndefined()
    expect(refusedAt(dict(count), { a: 1, b: 2 })).toBeUndefined()
    expect(refusedAt(dict(count), { a: 1, b: 'two' })).toBeDefined()
    for (const other of [[], 'a', null, 1]) expect(refusedAt(dict(count), other)).toBeDefined()
  })
})

describe('an object', () => {
  const shape = obj<{ id: string; size: number; note?: string }>({ id: text, size: count, note: maybe(text) })

  it('takes the fields it names, with or without an optional one, and fields it does not name', () => {
    expect(refusedAt(shape, { id: 'a', size: 1 })).toBeUndefined()
    expect(refusedAt(shape, { id: 'a', size: 1, note: 'n' })).toBeUndefined()
    expect(refusedAt(shape, { id: 'a', size: 1, more: [null] })).toBeUndefined()
  })

  it('refuses a field that is missing or of another type, naming the place of it', () => {
    expect(refusedAt(shape, { size: 1 }, 'thing')).toBe('The node’s answer has a bad thing.id.')
    expect(refusedAt(shape, { id: 'a', size: '1' }, 'thing')).toBe('The node’s answer has a bad thing.size.')
    expect(refusedAt(shape, { id: 'a', size: 1, note: 2 }, 'thing')).toBe('The node’s answer has a bad thing.note.')
    expect(refusedAt(shape, { id: 'a', size: 1, note: null })).toBeDefined()
    expect(refusedAt(shape, { id: 'a', size: 1, note: undefined })).toBeDefined()
  })

  it('refuses what is not an object', () => {
    for (const other of [null, [], 'a', 1, undefined]) expect(refusedAt(shape, other)).toBeDefined()
  })

  it('does not take a field of the prototype for one the object has', () => {
    expect(refusedAt(obj<{ toString: string }>({ toString: text }), {})).toBeDefined()
  })

  it('names the field of an object in a list by its place', () => {
    expect(refusedAt(obj<{ items: Array<{ id: string }> }>({ items: list(obj({ id: text })) }), { items: [{ id: 'a' }, { id: 2 }] }, 'thing')).toBe('The node’s answer has a bad thing.items.id.')
  })

  it('names a field of the top by its own name when the place is empty', () => {
    expect(refusedAt(shape, {}, '')).toBe('The node’s answer has a bad id.')
  })
})

describe('an object of which only a part is read', () => {
  interface Whole {
    id: string
    label: string
    size: number
  }
  const shape = partOf<Whole, 'id'>({ id: text })

  it('asks for the fields it names and for no other', () => {
    expect(() => shape.check({ id: 'a' }, 'x')).not.toThrow()
    expect(() => shape.check({ id: 'a', label: 3 }, 'x')).not.toThrow()
    expect(() => shape.check({ label: 'a' }, 'x')).toThrow(MalformedAnswer)
    expect(() => shape.check({ id: 3 }, 'x')).toThrow(MalformedAnswer)
    expect(() => shape.check([], 'x')).toThrow(MalformedAnswer)
  })
})

describe('an object that says what it is', () => {
  const shape = tagged<{ type: string }>('type', { box: obj({ size: count }) })

  it('checks the variant that its word names', () => {
    expect(refusedAt(shape, { type: 'box', size: 1 })).toBeUndefined()
    expect(refusedAt(shape, { type: 'box' })).toBeDefined()
    expect(refusedAt(shape, { type: 'box', size: 'big' })).toBeDefined()
  })

  it('lets through one of a kind the page does not know, as long as it says its word', () => {
    expect(refusedAt(shape, { type: 'sphere' })).toBeUndefined()
    expect(refusedAt(shape, { type: 'constructor' })).toBeUndefined()
    expect(refusedAt(shape, { type: '__proto__' })).toBeUndefined()
    expect(refusedAt(shape, {})).toBeDefined()
    expect(refusedAt(shape, { type: 1 })).toBeDefined()
    for (const other of [null, [], 'box']) expect(refusedAt(shape, other)).toBeDefined()
  })
})

describe('reading an answer', () => {
  it('gives the answer itself, not a copy, so that what a node adds is kept', () => {
    const answer = { id: 'a', extra: [1] }
    expect(reading(obj<{ id: string }>({ id: text }), 'thing')(answer)).toBe(answer)
  })

  it('names the answer in what it refuses', () => {
    expect(() => reading(obj<{ id: string }>({ id: text }), 'thing')({})).toThrow('The node’s answer has a bad thing.id.')
  })
})
