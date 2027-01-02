import { render, waitFor } from '@testing-library/react'
import { QueryClientProvider } from '@tanstack/react-query'
import { createQueryClient } from '@/api/queryClient'
import { I18nProvider } from '@/i18n'
import { InboxNotices } from './InboxNotices'

// A file of its own: once a test has loaded the frame, every later one of the same file finds it there.

const loaded = vi.hoisted(() => vi.fn())
vi.mock('./NoticesFrame', () => {
  loaded()
  return { NoticesFrame: () => null }
})

it('asks for the frame where the viewer may be told of their nodes, though nothing is known to be wrong, and else not', async () => {
  const at = (hasNodes: boolean) => (
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <I18nProvider initial="en">
        <InboxNotices isSeen teams={[]} unsent={{ unsent: 0, unknown: 0 }} onShowUnsent={() => undefined} isShort={false} hasNodes={hasNodes} />
      </I18nProvider>
    </QueryClientProvider>
  )
  const { rerender } = render(at(false))
  await new Promise((resolve) => setTimeout(resolve, 400))
  expect(loaded).not.toHaveBeenCalled()
  rerender(at(true))
  await waitFor(() => expect(loaded).toHaveBeenCalledOnce())
})
