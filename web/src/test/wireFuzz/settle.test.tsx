import { cleanup } from '@testing-library/react'
import { createApiClient } from '../../api/client'
import { renderApp } from '../render'
import { createTestNode } from '../testDevice'
import { FULL_NODE } from './harness'
import { ANSWER_MS, followCalls, settle } from './settle'
import { SURFACES } from './surfaces'

const ask = (path: string): Request => new Request(new URL(path, 'http://mock.local'))

/** A node whose answers come when the test says so. */
function heldNode() {
  const release: Array<() => void> = []
  const calls = followCalls(() => new Promise<Response>((resolve) => release.push(() => resolve(new Response('{}')))))
  return { calls, answerAll: () => release.forEach((answer) => answer()) }
}

/** Starts the wait and says whether it has ended. */
function begin(...args: Parameters<typeof settle>) {
  const state = { isOver: false }
  const wait = settle(...args).then(() => { state.isOver = true })
  return { wait, isOver: () => state.isOver }
}

describe('the wait for a page that is rendered against a node', () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] }))
  afterEach(() => {
    vi.useRealTimers()
    document.body.replaceChildren()
  })

  it('goes on while an answer is not there, though nothing on the page says that it is busy', async () => {
    const { calls, answerAll } = heldNode()
    void calls.handle(ask('/api/slow'))
    const { wait, isOver } = begin(calls)
    await vi.advanceTimersByTimeAsync(5000)
    expect(isOver()).toBe(false)
    answerAll()
    await vi.advanceTimersByTimeAsync(100)
    expect(isOver(), 'the page has had no time to draw the answer').toBe(false)
    await vi.advanceTimersByTimeAsync(200)
    await wait
    expect(isOver()).toBe(true)
  })

  it('names the path of an answer that never comes', async () => {
    const { calls } = heldNode()
    void calls.handle(ask('/api/never?of=this'))
    const told = expect(settle(calls)).rejects.toThrow(`no answer in ${ANSWER_MS} ms: /api/never`)
    await vi.advanceTimersByTimeAsync(ANSWER_MS + 100)
    await told
  })

  it('goes on while the page says that it is busy, and ends for one that says so for good', async () => {
    document.body.innerHTML = '<p aria-busy="true"></p>'
    const { wait, isOver } = begin(heldNode().calls)
    await vi.advanceTimersByTimeAsync(2500)
    expect(isOver()).toBe(false)
    await vi.advanceTimersByTimeAsync(600)
    await wait
  })

  it('goes on until the wanted path was asked for', async () => {
    const calls = followCalls(() => Promise.resolve(new Response('{}')))
    const { wait, isOver } = begin(calls, '/api/wanted')
    await vi.advanceTimersByTimeAsync(1000)
    expect(isOver()).toBe(false)
    await calls.handle(ask('/api/wanted'))
    await vi.advanceTimersByTimeAsync(300)
    expect(isOver()).toBe(true)
    await wait
  })

  it('counts a call that failed as one that is over', async () => {
    const calls = followCalls(() => Promise.reject(new Error('no network')))
    await expect(calls.handle(ask('/api/lost'))).rejects.toThrow('no network')
    expect(calls.waiting()).toEqual([])
    expect([...calls.paths]).toEqual(['/api/lost'])
  })
})

describe('the page of the plugins, whose team names come with the definition', () => {
  const definition = SURFACES.find((surface) => surface.name === 'orgDefinition')?.path

  /** What the page says once the wait is over, with the definition's answer `lateMs` late. */
  async function wordsWith(lateMs: number): Promise<string> {
    const node = createTestNode(FULL_NODE)
    const calls = followCalls(async (request) => {
      if (new URL(request.url).pathname === definition) await new Promise((resolve) => setTimeout(resolve, lateMs))
      return node.handle(request)
    })
    renderApp({ path: '/org?page=plugins', node, client: createApiClient(calls.handle), enrolled: true })
    await settle(calls)
    await vi.dynamicImportSettled()
    await settle(calls)
    const words = document.querySelector('.plugins')?.textContent ?? ''
    expect(calls.paths).toContain(definition)
    cleanup()
    return words
  }

  it('is not taken as done before the names are there', async () => {
    const atOnce = await wordsWith(0)
    expect(atOnce).toContain('app')
    expect(await wordsWith(1000)).toBe(atOnce)
  })
})
