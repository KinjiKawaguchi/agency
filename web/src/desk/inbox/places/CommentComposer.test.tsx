import { fireEvent, render, screen } from '@testing-library/react'
import { sampleTeamView } from '../../../api/teamview'
import { I18nProvider } from '../../../i18n'
import { teamOf } from '../../../test/views'
import type { Draft } from '../../drafts'
import { openItems } from '../../items'
import { CommentComposer } from './CommentComposer'

// The box to comment on its own, without the desk around it: what it does with Cmd or Ctrl and Enter is its own, whatever the desk's keys do after it.

const PROPOSAL = 'Add a second frontend agent'
const item = openItems([teamOf(sampleTeamView)]).find((one) => one.request.title === PROPOSAL)

function box(draft: Draft, isHeld = false) {
  const onSend = vi.fn()
  if (item === undefined) throw new Error('the sample has no proposal')
  render(
    <I18nProvider initial="en">
      <CommentComposer item={item} draft={draft} signing="ready" isHeld={isHeld} onChange={vi.fn()} onSend={onSend} id="words" />
    </I18nProvider>,
  )
  return { onSend, field: screen.getByRole('textbox', { name: 'Comment' }) }
}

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
})
