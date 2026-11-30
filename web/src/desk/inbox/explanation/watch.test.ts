import { acknowledged, confirmationShown, isHeld, watchSeeing } from './watch'

// The iPhone keeps the same watch (`ExplanationWatchTests`): a change holds deciding until it is read, and the first send after it is read is confirmed once.
describe('what the owner has been shown of an explanation', () => {
  it('holds nothing back for the explanation they were shown, and holds deciding for a replacement', () => {
    const watch = watchSeeing('first')
    expect(isHeld(watch, 'first')).toBe(false)
    expect(isHeld(watch, 'second')).toBe(true)
  })

  it('counts an explanation that appears or goes as a change too', () => {
    expect(isHeld(watchSeeing('null'), '{"summary":"x"}')).toBe(true)
    expect(isHeld(watchSeeing('{"summary":"x"}'), 'null')).toBe(true)
    expect(isHeld(watchSeeing('null'), 'null')).toBe(false)
  })

  it('makes the new explanation the one decisions are made on once it is read, and forces the next confirmation once', () => {
    const first = watchSeeing('first')
    expect(first.isConfirmationForced).toBe(false)
    const read = acknowledged(first, 'second')
    expect(isHeld(read, 'second')).toBe(false)
    expect(read.isConfirmationForced).toBe(true)
    const asked = confirmationShown(read)
    expect(asked.isConfirmationForced).toBe(false)
    // A later change is a change again.
    expect(isHeld(asked, 'first')).toBe(true)
    expect(acknowledged(asked, 'first').isConfirmationForced).toBe(true)
  })

  it('forces nothing when what is said to be read has not changed', () => {
    const watch = watchSeeing('first')
    const read = acknowledged(watch, 'first')
    expect(read).toBe(watch)
    expect(read.isConfirmationForced).toBe(false)
  })

  it('does not change the watch it is given', () => {
    const watch = watchSeeing('first')
    acknowledged(watch, 'second')
    confirmationShown(watch)
    expect(watch).toEqual({ seen: 'first', isConfirmationForced: false })
  })
})
