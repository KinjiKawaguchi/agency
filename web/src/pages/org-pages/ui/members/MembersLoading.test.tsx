import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { act, fireEvent, render, screen } from '@testing-library/react'
import { vi } from 'vitest'
import { I18nProvider } from '@/i18n'
import { MembersPending } from './MembersLoading'

it('offers another read during an automatic retry without saying the read failed', async () => {
  const client = new QueryClient({ defaultOptions: { queries: { retry: 1, retryDelay: 30_000 } } })
  const read = vi.fn<() => Promise<string>>().mockRejectedValueOnce(new Error('Temporarily unavailable')).mockResolvedValue('Alice')
  function Members() {
    const { data } = useQuery({ queryKey: ['members', 'acme'], queryFn: read })
    return data === undefined ? <MembersPending /> : <p>{data}</p>
  }
  vi.useFakeTimers()
  try {
    render(<QueryClientProvider client={client}><I18nProvider initial="en"><Members /></I18nProvider></QueryClientProvider>)
    await act(() => vi.advanceTimersByTimeAsync(3_999))
    expect(screen.getByRole('status')).toHaveTextContent('Loading…')
    expect(screen.queryByRole('button', { name: 'Load again' })).toBeNull()

    await act(() => vi.advanceTimersByTimeAsync(1))
    expect(screen.getByRole('status')).toHaveTextContent('Asking the node…')
    expect(screen.queryByRole('alert')).toBeNull()
    expect(read).toHaveBeenCalledTimes(1)

    fireEvent.click(screen.getByRole('button', { name: 'Load again' }))
    await act(() => vi.advanceTimersByTimeAsync(100))
    expect(read).toHaveBeenCalledTimes(2)
    expect(screen.getByText('Alice')).toBeInTheDocument()
  } finally {
    client.clear()
    vi.useRealTimers()
  }
})
