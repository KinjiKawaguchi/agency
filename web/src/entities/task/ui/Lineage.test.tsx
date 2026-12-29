import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import type { LineageNode } from '../model/lineage'
import { Lineage } from './Lineage'

const node = (ref: string, more: Partial<LineageNode> = {}): LineageNode => ({
  ref,
  team: 'app',
  title: `Task ${ref}`,
  state: 'inProgress',
  priority: undefined,
  isFromParent: false,
  isOwn: true,
  isBlocked: false,
  holder: undefined,
  progress: undefined,
  under: [],
  ...more,
})
const tree = [
  node('a#1', {
    isOwn: false,
    progress: { done: 1, total: 3 },
    under: [node('a#2', { isBlocked: true, priority: 'high', isFromParent: true, holder: { label: 'Lead', kind: 'agent' } }), node('a#3')],
  }),
  node('a#4', { isOwn: false, state: undefined, holder: { label: 'chief', kind: undefined } }),
]
const show = (props: Partial<Parameters<typeof Lineage>[0]> = {}) => (
  <I18nProvider initial="en">
    <Lineage nodes={tree} {...props} />
  </I18nProvider>
)
const rowOf = (title: string) => screen.getByRole('button', { name: new RegExp(title) }).closest('li') as HTMLElement
const lineOf = (title: string) => within(rowOf(title).querySelector('.lineage-row') as HTMLElement)

describe('the tree of tasks', () => {
  it('says of each its state, its priority, who holds it, whether it is blocked and how much of it is done', () => {
    render(show())
    expect(lineOf('Task a#1').getByRole('img', { name: '1 of 3 tasks under it done' })).toBeInTheDocument()
    const own = lineOf('Task a#2')
    expect(own.getByRole('img', { name: 'In progress' })).toBeInTheDocument()
    expect(own.getByRole('img', { name: /^Priority High.+/ })).toBeInTheDocument()
    expect(own.getByText('Held by Lead')).toBeInTheDocument()
    expect(own.getByText('Blocked')).toBeInTheDocument()
    expect(lineOf('Task a#3').queryByText('Blocked')).not.toBeInTheDocument()
    expect(rowOf('Task a#2')).toHaveAttribute('data-own')
    expect(rowOf('Task a#1')).not.toHaveAttribute('data-own')
  })

  it('draws no mark for what the board says nothing of, and a name for who the team does not list', () => {
    render(show())
    const bare = lineOf('Task a#4')
    expect(bare.queryByRole('img')).not.toBeInTheDocument()
    expect(bare.getByText('chief')).toBeInTheDocument()
  })

  it('shows at a press the reference and the way down to the task, and nothing at the next', async () => {
    render(show())
    const name = screen.getByRole('button', { name: 'Task a#2' })
    await userEvent.click(name)
    expect(name).toHaveAttribute('aria-expanded', 'true')
    expect(name).toHaveTextContent('a#2Task a#2')
    expect(rowOf('Task a#1')).toHaveAttribute('data-on')
    expect(rowOf('Task a#1')).not.toHaveAttribute('data-chosen')
    expect(rowOf('Task a#2')).toHaveAttribute('data-chosen')
    expect(rowOf('Task a#3')).not.toHaveAttribute('data-on')
    await userEvent.click(name)
    expect(name).toHaveAttribute('aria-expanded', 'false')
    expect(rowOf('Task a#1')).not.toHaveAttribute('data-on')
  })

  it('leaves what is open to the page that opens tasks', async () => {
    const open = vi.fn()
    const { rerender } = render(show({ open }))
    await userEvent.click(screen.getByRole('button', { name: 'Task a#3' }))
    expect(open).toHaveBeenLastCalledWith(tree[0]?.under[1])
    expect(rowOf('Task a#3')).not.toHaveAttribute('data-chosen')
    rerender(show({ open, opened: 'a#3' }))
    expect(rowOf('Task a#3')).toHaveAttribute('data-chosen')
    await userEvent.click(screen.getByRole('button', { name: /Task a#3/ }))
    expect(open).toHaveBeenLastCalledWith(undefined)
  })
})
