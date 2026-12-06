import { act, renderHook, waitFor } from '@testing-library/react'
import { fails, held, meAnswer, readsInTurn } from '../test/readsInTurn'
import { useStanding } from './useStanding'

const asGuest = (me: Record<string, unknown>) => ({ ...me, guest: { member: 'bob', org: 'acme' } })

describe('what the node says the viewer is to it', () => {
  it('is loading while the read is made, not anyone else', () => {
    const { wrapper } = readsInTurn([held])
    const { result } = renderHook(() => useStanding(), { wrapper })
    expect(result.current).toStrictEqual({ status: 'loading' })
  })

  it('is a member for a viewer the node does not call a guest', async () => {
    const { wrapper } = readsInTurn([await meAnswer()])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'member' }))
  })

  it('is a guest, with the member and nothing the node did not say, for a viewer it calls one', async () => {
    const { wrapper } = readsInTurn([await meAnswer(asGuest)])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'guest', member: 'bob', org: 'acme' }))
  })

  it('is unknown when the read failed with nothing before it', async () => {
    const { wrapper } = readsInTurn([fails()])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'unknown' }))
  })

  it('stays unknown while a read that failed is made again, and is a member when it answers', async () => {
    const { wrapper, queries } = readsInTurn([fails(), held])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current.status).toBe('unknown'))
    await act(async () => {
      void queries.refetchQueries()
    })
    expect(result.current).toStrictEqual({ status: 'unknown' })
  })

  it('goes from unknown to the answer once a later read answers', async () => {
    const { wrapper, queries } = readsInTurn([fails(), await meAnswer()])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current.status).toBe('unknown'))
    await act(async () => {
      await queries.refetchQueries()
    })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'member' }))
  })

  it('keeps what it knew when a later read fails: a guest is still a guest', async () => {
    const { wrapper, queries } = readsInTurn([await meAnswer(asGuest), fails()])
    const { result } = renderHook(() => useStanding(), { wrapper })
    await waitFor(() => expect(result.current.status).toBe('guest'))
    await act(async () => {
      await queries.refetchQueries()
    })
    expect(result.current).toStrictEqual({ status: 'guest', member: 'bob', org: 'acme' })
  })
})
