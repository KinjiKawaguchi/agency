import { renderHook, waitFor } from '@testing-library/react'
import { fails, held, readsInTurn } from '../../../test/readsInTurn'
import { useRichRequests } from './useRichRequests'

const aboutListing = (capabilities: string[]) => () => Response.json({ name: 'agency', version: '1', capabilities })

describe('whether the node lists rich requests', () => {
  it('is no while the node has not said, and when it could not', async () => {
    const asking = renderHook(() => useRichRequests(true), { wrapper: readsInTurn([held]).wrapper })
    expect(asking.result.current).toBe(false)
    const failed = renderHook(() => useRichRequests(true), { wrapper: readsInTurn([fails()]).wrapper })
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(failed.result.current).toBe(false)
  })

  it('is yes only for a node that lists it', async () => {
    const lists = renderHook(() => useRichRequests(true), { wrapper: readsInTurn([aboutListing(['richRequests'])]).wrapper })
    await waitFor(() => expect(lists.result.current).toBe(true))
    const other = readsInTurn([aboutListing(['effort'])])
    const lacks = renderHook(() => useRichRequests(true), { wrapper: other.wrapper })
    await waitFor(() => expect(other.asked()).toBe(1))
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(lacks.result.current).toBe(false)
  })

  it('asks the node nothing for a request that has no explanation', async () => {
    const quiet = readsInTurn([aboutListing(['richRequests'])])
    const { result } = renderHook(() => useRichRequests(false), { wrapper: quiet.wrapper })
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(result.current).toBe(false)
    expect(quiet.asked()).toBe(0)
  })
})
