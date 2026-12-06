import { act, render, screen } from '@testing-library/react'
import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { I18nProvider, useI18n } from '../i18n'
import { failureText } from './failure'

/** A read that ends only when the page cancels it, as a call to the node ends when its signal aborts. */
function Reading() {
  const { t } = useI18n()
  const { error, fetchStatus } = useQuery({
    queryKey: ['cancelled-read'],
    queryFn: ({ signal }) => new Promise<string>((_resolve, reject) => signal.addEventListener('abort', () => reject(new DOMException('The operation was aborted.', 'AbortError')))),
    retry: false,
  })
  return <p>{error === null ? `read: ${fetchStatus}` : failureText(t, error)}</p>
}

describe('a read the page cancels itself', () => {
  it('is not a failure of the node: no screen says that the node cannot be reached', async () => {
    const client = new QueryClient()
    render(
      <I18nProvider initial="en">
        <QueryClientProvider client={client}>
          <Reading />
        </QueryClientProvider>
      </I18nProvider>,
    )
    expect(await screen.findByText('read: fetching')).toBeInTheDocument()
    await act(() => client.cancelQueries({ queryKey: ['cancelled-read'] }))
    expect(screen.queryByText('The node cannot be reached. Try again in a moment.')).toBeNull()
    expect(client.getQueryState(['cancelled-read'])?.error ?? null).toBeNull()
  })
})
