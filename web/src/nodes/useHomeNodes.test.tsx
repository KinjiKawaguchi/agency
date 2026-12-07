import { renderHook, waitFor } from '@testing-library/react'
import { fails, held, meAnswer, readsInTurn } from '../test/readsInTurn'
import { useHomeNodes } from './useHomeNodes'

const withNodes = (me: Record<string, unknown>) => ({ ...me, homeNodes: [{ label: 'Office node', url: 'https://office.example.com' }] })
const labelsOf = (listed: readonly { label: string }[]): string[] => listed.map((one) => one.label)

describe('the home nodes the page lists', () => {
  beforeEach(() => window.localStorage.clear())

  it('lists the ones the node names once it has said who the viewer is', async () => {
    const { wrapper } = readsInTurn([await meAnswer(withNodes)])
    const { result } = renderHook(() => useHomeNodes(), { wrapper })
    await waitFor(() => expect(labelsOf(result.current.listed)).toStrictEqual(['Office node']))
    expect(result.current.listed[0]?.isFromNode).toBe(true)
  })

  it('lists only the owner’s own while the viewer is read, and when it could not be', async () => {
    window.localStorage.setItem('agency.homeNodes', JSON.stringify({ others: [{ label: 'Home node', origin: 'https://home.example.com' }] }))
    const loading = renderHook(() => useHomeNodes(), { wrapper: readsInTurn([held]).wrapper })
    expect(labelsOf(loading.result.current.listed)).toStrictEqual(['Home node'])
    const failed = renderHook(() => useHomeNodes(), { wrapper: readsInTurn([fails()]).wrapper })
    await waitFor(() => expect(labelsOf(failed.result.current.listed)).toStrictEqual(['Home node']))
  })
})
