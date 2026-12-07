import { renderHook, waitFor } from '@testing-library/react'
import { fails, held, meAnswer, readsInTurn } from '../test/readsInTurn'
import { useOrgLabel } from './orgLabel'

const named = (me: Record<string, unknown>) => ({ ...me, orgs: [{ id: 'acme', label: 'Acme Labs', isRoot: false, teams: [] }] })

describe('the name of an org as its owner wrote it', () => {
  it('is the org’s id while the viewer is read, and when the read failed', async () => {
    const loading = renderHook(() => useOrgLabel()('acme'), { wrapper: readsInTurn([held]).wrapper })
    expect(loading.result.current).toBe('acme')
    const failed = renderHook(() => useOrgLabel()('acme'), { wrapper: readsInTurn([fails()]).wrapper })
    await waitFor(() => expect(failed.result.current).toBe('acme'))
  })

  it('is the label the node gave once the viewer is read, and the id for an org the node does not list', async () => {
    const { wrapper } = readsInTurn([await meAnswer(named)])
    const { result } = renderHook(() => ({ known: useOrgLabel()('acme'), other: useOrgLabel()('club') }), { wrapper })
    await waitFor(() => expect(result.current).toStrictEqual({ known: 'Acme Labs', other: 'club' }))
  })
})
