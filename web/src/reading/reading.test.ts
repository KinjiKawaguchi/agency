import { complete, completeOf, countOf, errorOf, loading, mapReading, partial, readingOfParts, unreadable, type Reading } from './reading'
import { PLACEHOLDER_PART, readingOfQuery } from './useReading'

const names = ['loading', 'partial', 'unreadable', 'complete'] as const
const all: Record<(typeof names)[number], Reading<readonly string[]>> = {
  loading: loading(),
  partial: partial(['a'], [{ part: 'b', state: 'loading' }]),
  unreadable: unreadable([{ why: 'The node is down.' }]),
  complete: complete(['a', 'b']),
}

describe('a reading', () => {
  it('has the shape its cases name, and a complete one carries refreshFailed only when a later read failed', () => {
    expect(complete(1)).toStrictEqual({ status: 'complete', value: 1 })
    expect(complete(1, 'later read failed')).toStrictEqual({ status: 'complete', value: 1, refreshFailed: 'later read failed' })
    expect(partial(1, [{ part: 'b', state: 'loading' }])).toStrictEqual({ status: 'partial', readSoFar: 1, missing: [{ part: 'b', state: 'loading' }] })
    expect(unreadable([{ why: 'down' }])).toStrictEqual({ status: 'unreadable', failures: [{ why: 'down' }] })
    expect(loading()).toStrictEqual({ status: 'loading' })
  })
})

describe('a count', () => {
  it('is a number only from a complete reading, and undefined from every other, so that no screen can draw 0 for what it has not read', () => {
    expect(countOf(all.complete, (list) => list.length)).toBe(2)
    expect(countOf(complete<readonly string[]>([]), (list) => list.length)).toBe(0)
    for (const name of ['loading', 'partial', 'unreadable'] as const) expect(countOf(all[name], (list) => list.length), name).toBeUndefined()
  })

  it('does not ask for the count of what was not read', () => {
    let asked = 0
    for (const name of names) countOf(all[name], (list) => ((asked += 1), list.length))
    expect(asked).toBe(1)
  })
})

describe('the failure of a reading as an error', () => {
  it('is the error the read threw, so that a screen can tell a 403 from a 503', () => {
    const cause = new Error('down')
    expect(errorOf([{ why: 'down', cause }, { why: 'later' }])).toBe(cause)
  })

  it('is an error of the words given when what failed was not an error, and says that the read failed when it gave none', () => {
    expect(errorOf([{ why: 'refused', cause: 'a string' }]).message).toBe('refused')
    expect(errorOf([]).message).toBe('the read failed')
    expect(errorOf([{ why: '' }]).message).toBe('')
  })
})

describe('what a reading holds of the whole', () => {
  it('is the value of a complete reading, empty or not, and nothing of the others, which hold no whole', () => {
    expect(completeOf(all.complete)).toEqual(['a', 'b'])
    expect(completeOf(complete<readonly string[]>([]))).toEqual([])
    for (const name of ['loading', 'partial', 'unreadable'] as const) expect(completeOf(all[name]), name).toBeUndefined()
  })
})

describe('mapReading', () => {
  it('works on the content of a complete reading and of a partial one, and keeps the status, the missing parts and the failures', () => {
    expect(mapReading(all.complete, (list) => list.length)).toEqual(complete(2))
    expect(mapReading(complete(['a'], 'later read failed'), (list) => list.length)).toEqual(complete(1, 'later read failed'))
    expect(mapReading(all.partial, (list) => list.length)).toEqual(partial(1, [{ part: 'b', state: 'loading' }]))
    expect(mapReading(all.loading, (list) => list.length)).toEqual(loading())
    expect(mapReading(all.unreadable, (list) => list.length)).toEqual(unreadable([{ why: 'The node is down.' }]))
  })
})

describe('the reading of a read in parts', () => {
  const read = { part: 'app', reading: complete(['x']) }
  const waiting = { part: 'site', reading: loading<readonly string[]>() }
  const failed = { part: 'docs', reading: unreadable<readonly string[]>([{ why: 'did not answer' }]) }

  it('is complete only when every part is, with each part’s value', () => {
    expect(readingOfParts([read, { part: 'web', reading: complete(['y']) }])).toEqual(complete([{ part: 'app', value: ['x'] }, { part: 'web', value: ['y'] }]))
  })

  it('is complete when there are no parts: an org with no teams has no tasks, which is true', () => {
    expect(readingOfParts<string, readonly string[]>([])).toEqual(complete([]))
  })

  it('is partial when some parts are read and the rest are not, naming each missing part with its state and reason', () => {
    expect(readingOfParts([read, waiting, failed])).toEqual(
      partial([{ part: 'app', value: ['x'] }], [{ part: 'site', state: 'loading' }, { part: 'docs', state: 'unreadable', why: 'did not answer' }]),
    )
  })

  it('names a part that failed without a reason as missing, with no reason made up', () => {
    expect(readingOfParts([read, { part: 'docs', reading: unreadable<readonly string[]>([]) }])).toStrictEqual(partial([{ part: 'app', value: ['x'] }], [{ part: 'docs', state: 'unreadable' }]))
  })

  it('counts a part that is itself partial as read so far and as missing', () => {
    expect(readingOfParts([{ part: 'app', reading: all.partial }])).toEqual(partial([{ part: 'app', value: ['a'] }], [{ part: 'app', state: 'partial' }]))
  })

  it('is loading while any part is still asked and none is read, even if another has failed', () => {
    expect(readingOfParts([waiting, failed])).toEqual(loading())
  })

  it('is unreadable when every part has failed, with each failure named by its part', () => {
    expect(readingOfParts([failed, { part: 'api', reading: unreadable<readonly string[]>([{ why: 'refused' }]) }])).toEqual(
      unreadable([{ part: 'docs', why: 'did not answer' }, { part: 'api', why: 'refused' }]),
    )
  })

  it('is never complete while a part is not, however the parts are ordered', () => {
    for (const parts of [[read, waiting], [waiting, read], [failed, read], [read, failed]]) expect(readingOfParts(parts).status).not.toBe('complete')
  })
})

describe('the reading of a TanStack result', () => {
  const error = new Error('The node is down.')

  it('is loading while there is no answer and no failure', () => {
    expect(readingOfQuery({ data: undefined, error: null, isPlaceholderData: false })).toStrictEqual(loading())
  })

  it('is the answer, complete', () => {
    expect(readingOfQuery({ data: ['a'], error: null, isPlaceholderData: false })).toStrictEqual(complete(['a']))
  })

  it('is complete, empty, for an answer that is empty: 0 means 0 once the node has said it', () => {
    expect(readingOfQuery({ data: [], error: null, isPlaceholderData: false })).toStrictEqual(complete([]))
  })

  it('is unreadable for a failure with nothing read, keeping the failure itself', () => {
    expect(readingOfQuery({ data: undefined, error, isPlaceholderData: false })).toStrictEqual(unreadable([{ why: 'The node is down.', cause: error }]))
  })

  it('keeps an answer after a later read failed, and says the read failed', () => {
    expect(readingOfQuery({ data: ['a'], error, isPlaceholderData: false })).toStrictEqual(complete(['a'], 'The node is down.'))
  })

  it('is partial for placeholder data, the answer to another question, so a screen may keep it in view and cannot count it', () => {
    const reading = readingOfQuery({ data: ['old'], error: null, isPlaceholderData: true })
    expect(reading).toStrictEqual(partial(['old'], [{ part: PLACEHOLDER_PART, state: 'loading' }]))
    // The name of the missing part is what a screen may say of it.
    expect(reading.status === 'partial' && reading.missing[0]?.part).toBe('the one asked')
    expect(countOf(reading, (list) => list.length)).toBeUndefined()
  })
})
