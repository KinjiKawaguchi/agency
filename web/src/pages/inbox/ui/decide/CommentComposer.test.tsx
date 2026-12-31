import { fireEvent, render, screen } from '@testing-library/react'
import { sampleTeamView } from '@/api/teamview'
import type { SigningState } from '@/entities/device-key'
import { I18nProvider } from '@/i18n'
import { teamOf } from '@/test/views'
import type { Draft } from '@/entities/draft'
import { openItems, type DeskItem } from '@/entities/request'
import { CommentComposer } from './CommentComposer'

// What it says, with its link, is in CannotSignBox.test.tsx.
vi.mock('./CannotSign', () => ({ CannotSign: () => <p>Why this device cannot sign</p> }))

// The box to comment on its own, without the desk around it: what it does with Cmd or Ctrl and Enter is its own, whatever the desk's keys do after it.

const PROPOSAL = 'Add a second frontend agent'
const item = openItems([teamOf(sampleTeamView)]).find((one) => one.request.title === PROPOSAL)

function box(draft: Draft, isHeld = false, shown: DeskItem | undefined = item, signing: SigningState = 'ready') {
  const onSend = vi.fn()
  if (shown === undefined) throw new Error('the sample has no proposal')
  const { unmount } = render(
    <I18nProvider initial="en">
      <CommentComposer item={shown} draft={draft} signing={signing} isHeld={isHeld} onChange={vi.fn()} onSend={onSend} id="words" />
    </I18nProvider>,
  )
  return { onSend, unmount, field: screen.getByRole('textbox', { name: 'Comment' }) }
}

describe('who a comment reaches', () => {
  it('names the author of the request in view under the name of the field: the person it was drafted by, or else who it is from', () => {
    if (item === undefined) throw new Error('the sample has no proposal')
    const drafter = item.drafter?.label
    expect(drafter).toBeDefined()
    const { unmount, field } = box({ text: '', choice: null })
    expect(field).toHaveAccessibleDescription(`Sent without a decision, it reaches ${drafter} and waits for a reply.`)
    expect(screen.getByText(/it reaches .+ and waits/).closest('[data-slot="info-content"]')).toBeNull()
    unmount()
    const other = box({ text: '', choice: null }, false, { ...item, request: { ...item.request, from: 'ci-bot' }, drafter: undefined })
    expect(other.field).toHaveAccessibleDescription('Sent without a decision, it reaches ci-bot and waits for a reply.')
  })
})

describe('the box to comment and its key', () => {
  it('sends a comment with Cmd or Ctrl and Enter, and takes the key for itself, so that the desk does not decide with what was picked', () => {
    const { onSend, field } = box({ text: 'A note.', choice: 'approve' })
    expect(fireEvent.keyDown(field, { key: 'Enter', metaKey: true })).toBe(false)
    expect(fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true })).toBe(false)
    expect(onSend.mock.calls).toEqual([[true], [true]])
  })

  it('leaves Enter alone to the box, a new line', () => {
    const { onSend, field } = box({ text: 'A note.', choice: null })
    expect(fireEvent.keyDown(field, { key: 'Enter' })).toBe(true)
    expect(onSend).not.toHaveBeenCalled()
  })

  it('sends nothing by the Enter of an IME composition, and leaves that key to the composition', () => {
    const { onSend, field } = box({ text: 'かんじ', choice: null })
    expect(fireEvent.keyDown(field, { key: 'Enter', metaKey: true, isComposing: true })).toBe(true)
    expect(fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true, keyCode: 229 })).toBe(true)
    expect(onSend).not.toHaveBeenCalled()
  })

  it.each([
    ['empty', { text: '  ', choice: null }, false],
    ['over the limit', { text: 'x'.repeat(4001), choice: null }, false],
    ['held until the explanation is read', { text: 'A note.', choice: null }, true],
  ] as const)('sends nothing while the words are %s, and still takes the key', (_, draft, isHeld) => {
    const { onSend, field } = box(draft, isHeld)
    expect(fireEvent.keyDown(field, { key: 'Enter', metaKey: true })).toBe(false)
    expect(onSend).not.toHaveBeenCalled()
  })

  it.each(['not-added', 'unsupported'] as const)('takes words on a device that cannot sign (%s), says why in the place of the button, and sends nothing by the key', (signing) => {
    const { onSend, field } = box({ text: 'A note.', choice: null }, false, item, signing)
    expect(field).toBeEnabled()
    expect(screen.getByText('Why this device cannot sign')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Send a comment' })).not.toBeInTheDocument()
    expect(fireEvent.keyDown(field, { key: 'Enter', metaKey: true })).toBe(false)
    expect(onSend).not.toHaveBeenCalled()
  })
})
