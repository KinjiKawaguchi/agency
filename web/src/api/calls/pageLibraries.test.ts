// @vitest-environment jsdom
import { ApiError } from '../errors'
import { createApiClient } from '../client'
import { LIBRARY_ROUTE, pageLibraryCalls } from './pageLibraries'

// A library of a request's page is asked of the home node with the app's own sign-in, by the exact address, and comes back byte for byte: it is code, so no character of it is a label to make printable.

const ADDRESS = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
const abort = new AbortController()

function clientAnswering(answer: () => Response): { calls: ReturnType<typeof pageLibraryCalls>; requests: Request[] } {
  const requests: Request[] = []
  const api = createApiClient((request) => {
    requests.push(request)
    return Promise.resolve(answer())
  })
  return { calls: api.calls(pageLibraryCalls), requests }
}

describe('the call that gives a library of a page', () => {
  it('asks the node, and nobody else, for the exact address, as a file', async () => {
    const { calls, requests } = clientAnswering(() => new Response('window.counter = 1'))
    await calls.pageLibrary(ADDRESS, abort.signal)
    expect(requests).toHaveLength(1)
    const [request] = requests
    expect(new URL(request?.url ?? '').origin).toBe(window.location.origin)
    expect(new URL(request?.url ?? '').pathname).toBe(LIBRARY_ROUTE.replace('GET ', ''))
    expect(new URL(request?.url ?? '').searchParams.get('url')).toBe(ADDRESS)
    expect(request?.method).toBe('GET')
    expect(request?.headers.get('accept')).toBe('application/octet-stream')
    expect(request?.headers.has('x-agency-token')).toBe(false)
  })

  it('gives the bytes exactly as they came, with a character the screens print as `?` and bytes that are not text left as they are', async () => {
    const text = 'var zero = "\u200b"; /* \u202e */'
    const bytes = new Uint8Array([0x61, 0xff, 0x00, 0x62])
    const first = clientAnswering(() => new Response(text, { headers: { 'content-type': 'application/octet-stream' } }))
    expect(new TextDecoder().decode(await first.calls.pageLibrary(ADDRESS, abort.signal))).toBe(text)
    const second = clientAnswering(() => new Response(bytes))
    expect(Array.from(new Uint8Array(await second.calls.pageLibrary(ADDRESS, abort.signal)))).toEqual([0x61, 0xff, 0x00, 0x62])
  })

  it('rejects with the node’s refusal, and with nothing of the answer taken for a library', async () => {
    const refused = clientAnswering(() => new Response(JSON.stringify({ error: 'not on the list' }), { status: 400, headers: { 'content-type': 'application/json' } }))
    await expect(refused.calls.pageLibrary(ADDRESS, abort.signal)).rejects.toMatchObject({ status: 400, message: 'not on the list' })
    await expect(refused.calls.pageLibrary(ADDRESS, abort.signal)).rejects.toBeInstanceOf(ApiError)
    const missing = clientAnswering(() => new Response('', { status: 404 }))
    await expect(missing.calls.pageLibrary(ADDRESS, abort.signal)).rejects.toMatchObject({ status: 404 })
  })

  it('is cancelled with the signal it is given', async () => {
    const stop = new AbortController()
    const api = createApiClient((request) => new Promise<Response>((_resolve, reject) => request.signal.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')))))
    const asking = api.calls(pageLibraryCalls).pageLibrary(ADDRESS, stop.signal)
    stop.abort()
    await expect(asking).rejects.toMatchObject({ name: 'AbortError' })
  })
})
