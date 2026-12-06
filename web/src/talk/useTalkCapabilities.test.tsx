import { renderHook, waitFor } from '@testing-library/react'
import { fails, held, readsInTurn } from '../test/readsInTurn'
import { useTalkCapabilities } from './useTalkCapabilities'

const aboutListing = (capabilities: string[]) => () => Response.json({ name: 'agency', version: '1', capabilities })

describe('what the node lists for the talk list', () => {
  it('offers nothing of this while the node has not said what it lists, and when it could not', async () => {
    const asking = renderHook(() => useTalkCapabilities(), { wrapper: readsInTurn([held]).wrapper })
    expect(asking.result.current).toStrictEqual({ canSearch: false, canCountUnread: false })
    const failed = renderHook(() => useTalkCapabilities(), { wrapper: readsInTurn([fails()]).wrapper })
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(failed.result.current).toStrictEqual({ canSearch: false, canCountUnread: false })
  })

  it('offers each thing the node lists, and only that', async () => {
    const search = renderHook(() => useTalkCapabilities(), { wrapper: readsInTurn([aboutListing(['conversationSearch'])]).wrapper })
    await waitFor(() => expect(search.result.current).toStrictEqual({ canSearch: true, canCountUnread: false }))
    const unread = renderHook(() => useTalkCapabilities(), { wrapper: readsInTurn([aboutListing(['conversationUnread'])]).wrapper })
    await waitFor(() => expect(unread.result.current).toStrictEqual({ canSearch: false, canCountUnread: true }))
    const both = renderHook(() => useTalkCapabilities(), { wrapper: readsInTurn([aboutListing(['conversationSearch', 'conversationUnread'])]).wrapper })
    await waitFor(() => expect(both.result.current).toStrictEqual({ canSearch: true, canCountUnread: true }))
  })
})
