import { render, screen } from '@testing-library/react'
import type { SnapshotSource } from '../api/clientApi'
import { I18nProvider } from '../i18n'
import { ReplicaNotice } from './ReplicaNotice'

const show = (source: SnapshotSource) =>
  render(
    <I18nProvider initial="en">
      <ReplicaNotice source={source} />
    </I18nProvider>,
  )

describe('the notice of a copy that could not be renewed', () => {
  it('says the sentence the team’s node gave, as plain text cut at 200 characters', () => {
    show({ kind: 'replica', triedAt: '2026-12-06T09:00:00Z', error: `<a href="https://example.test">${'because '.repeat(60)}end</a>` })
    const notice = screen.getByRole('status')
    expect(notice.textContent).toContain('<a href="https://example.test">because')
    expect(notice.textContent?.endsWith('…')).toBe(true)
    expect(notice.querySelector('a')).toBeNull()
    expect(notice.textContent?.length).toBeLessThan(330)
  })

  it('is not drawn for a local team or a copy with no error', () => {
    show({ kind: 'local' })
    show({ kind: 'replica', triedAt: '2026-12-06T09:00:00Z' })
    expect(screen.queryByRole('status')).toBeNull()
  })
})
