import { catalogOf } from './registry'
import './areas/all'

// "The node cannot be reached" is said by the frame (`app.unreachable`, for every failed read), by the inbox's failed state and by the claim page. The inbox and claim words are
// read as text by the desktop and iPhone tools, and are lazy areas of their own, so they cannot point at the frame's: each keeps its copy, and this keeps the copies one sentence.
describe.each(['en', 'ja'] as const)('the sentence for a node that cannot be reached, in %s', (locale) => {
  const words = catalogOf(locale)

  it('is the same in the frame, the inbox and the claim page', () => {
    expect(words.app.unreachable).not.toBe('')
    expect(words.desk.inbox.failed.unreachable).toBe(words.app.unreachable)
    expect(words.claim.problems.unreachable).toBe(words.app.unreachable)
  })
})
