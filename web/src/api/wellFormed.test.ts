// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { ApiError, createApiClient } from './client'
import { MalformedAnswer } from './malformedAnswer'
import { parseAnswer } from './wellFormed'

const HIGH = String.fromCharCode(0xd83d)
const LOW = String.fromCharCode(0xde00)
const PAIR = `${HIGH}${LOW}`
/** The JSON text of a value that holds `text` as a string, with each surrogate written as an escape, as JSON writes it. */
const json = (value: unknown): string => JSON.stringify(value)

describe('the JSON of an answer', () => {
  it('takes text with whole characters, whatever they are', () => {
    expect(parseAnswer(json({ a: `x${PAIR}y`, b: [PAIR, PAIR + PAIR] }), true)).toEqual({ a: `x${PAIR}y`, b: [PAIR, PAIR + PAIR] })
    expect(parseAnswer(json({ [PAIR]: 1 }), true)).toEqual({ [PAIR]: 1 })
  })

  it.each([
    ['a high half at the end', HIGH],
    ['a high half before another character', `${HIGH}a`],
    ['a high half before another high half', `${HIGH}${HIGH}${LOW}`],
    ['a low half at the start', LOW],
    ['a low half after another character', `a${LOW}`],
    ['a low half after a pair', `${PAIR}${LOW}`],
  ])('refuses %s, in a text, in a name, and deep in the answer', (_kind, text) => {
    expect(() => parseAnswer(json(text), true)).toThrow(MalformedAnswer)
    expect(() => parseAnswer(json(text), true)).toThrow('has a bad text.')
    expect(() => parseAnswer(json({ [text]: 1 }), true)).toThrow(MalformedAnswer)
    expect(() => parseAnswer(json({ a: [{ b: [text] }] }), true)).toThrow(MalformedAnswer)
  })

  it('does not look when it is not asked to', () => {
    expect(parseAnswer(json({ a: HIGH }), false)).toEqual({ a: HIGH })
  })

  it('is an empty object when the text is not JSON', () => {
    for (const text of ['', 'nope', '{"a":', '<html>']) {
      expect(parseAnswer(text, true)).toEqual({})
      expect(parseAnswer(text, false)).toEqual({})
    }
  })
})

describe('a call that is answered with a lone surrogate', () => {
  const answering = (body: string, status = 200) => createApiClient(() => Promise.resolve(new Response(body, { status, headers: { 'content-type': 'application/json' } })))

  it('fails as the node not answering when it is a read, though the answer is what the route promises but for the text', async () => {
    expect(await answering(json({ entries: [], note: 'whole' })).decisions(10)).toEqual({ entries: [], note: 'whole' })
    const failure = await answering(json({ entries: [], note: HIGH })).decisions(10).then(
      () => undefined,
      (error: unknown) => error,
    )
    expect(failure).toBeInstanceOf(ApiError)
    expect((failure as ApiError).status).toBe(503)
    expect((failure as ApiError).message).toBe('The node’s answer has a bad text.')
  })

  it('fails as the node not answering when the body of a read cannot be read to its end, and keeps the status of a refusal', async () => {
    const broken = (status: number) => createApiClient(() => Promise.resolve(new Response(new ReadableStream({ start: (controller) => controller.error(new Error('the connection dropped')) }), { status })))
    const failure = await broken(200).me().then(
      () => undefined,
      (error: unknown) => error,
    )
    expect((failure as ApiError).status).toBe(503)
    const refused = await broken(502).me().then(
      () => undefined,
      (error: unknown) => error,
    )
    expect(refused).toBeInstanceOf(ApiError)
    expect((refused as ApiError).status).toBe(502)
    expect((refused as ApiError).message).toBe('HTTP 502')
  })

  it('keeps the node’s own refusal as it is, whatever its words hold', async () => {
    const failure = await answering(json({ error: `no ${HIGH}` }), 403).me().then(
      () => undefined,
      (error: unknown) => error,
    )
    expect((failure as ApiError).status).toBe(403)
    expect((failure as ApiError).message).toBe(`no ${HIGH}`)
  })

  it('does not refuse the answer of a write: it has been made', async () => {
    const written = await answering(json({ outcome: 'applied', note: HIGH })).decideSigned('acme', 'app', { envelope: { body: { payload: {} } } as never, title: 't' }).then(
      (result) => result,
      (error: unknown) => error,
    )
    expect(written).toMatchObject({ outcome: 'applied' })
  })
})
