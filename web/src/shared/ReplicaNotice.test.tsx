import { render, screen } from '@testing-library/react'
import type { SnapshotSource } from '../api/clientApi'
import { I18nProvider } from '../i18n'
import type { Locale } from '../i18n/locale'
import { ReplicaNotice } from './ReplicaNotice'

const show = (source: SnapshotSource, locale: Locale = 'en') =>
  render(
    <I18nProvider initial={locale}>
      <ReplicaNotice source={source} />
    </I18nProvider>,
  )

const TRIED = '2026-12-06T09:00:00Z'
const READ = '2026-12-06T08:00:00Z'
/** A code a newer node may give: it is not on the list this client was built with. */
const NEWER = 'sinceThen' as unknown as 'unknown'

describe('the notice of a copy that could not be renewed', () => {
  it('says the sentence the team’s node gave, as plain text cut at 200 characters, when it gave no code', () => {
    show({ kind: 'replica', triedAt: TRIED, error: `<a href="https://example.test">${'because '.repeat(60)}end</a>` })
    const notice = screen.getByRole('status')
    expect(notice.textContent).toContain('<a href="https://example.test">because')
    expect(notice.textContent?.endsWith('…')).toBe(true)
    expect(notice.querySelector('a')).toBeNull()
    expect(notice.textContent?.length).toBeLessThan(330)
  })

  it('is not drawn for a local team or a copy with no error', () => {
    show({ kind: 'local' })
    show({ kind: 'replica', triedAt: TRIED })
    expect(screen.queryByRole('status')).toBeNull()
  })

  describe.each([
    ['couldNotReach', 'This node could not get an answer from the team’s node.', 'このノードは、チームのノードから答えを得られませんでした。'],
    ['refused', 'The team’s node answered with an error.', 'チームのノードがエラーを返しました。'],
    ['notServed', 'The team’s node does not offer what was asked.', 'チームのノードは、求めたものを提供していません。'],
    ['badAnswer', 'The team’s node gave an answer that could not be used.', 'チームのノードが返した答えは、使えませんでした。'],
    ['notAsked', 'This node has not asked the team’s node yet.', 'このノードは、まだチームのノードに問い合わせていません。'],
  ] as const)('with the code %s', (errorCode, english, japanese) => {
    it('says it in the web’s words after the line about the copy, and draws nothing the node wrote', () => {
      show({ kind: 'replica', fetchedAt: READ, triedAt: TRIED, error: 'the node wrote this', errorCode })
      expect(screen.getByRole('status').textContent).toMatch(new RegExp(`^Showing a copy of this team from .*\\. ${english}$`))
      expect(screen.getByRole('status').textContent).not.toContain('the node wrote this')
    })

    it('says it in Japanese, and for a team that has not been read at all', () => {
      show({ kind: 'replica', fetchedAt: READ, triedAt: TRIED, error: 'the node wrote this', errorCode }, 'ja')
      expect(screen.getByRole('status').textContent).toMatch(new RegExp(`^このチームは .* に読んだ写しを表示しています。${japanese}$`))
      show({ kind: 'replica', triedAt: TRIED, errorCode }, 'ja')
      expect(screen.getAllByRole('status')[1]?.textContent).toBe(`このチームは、まだ読めていません。${japanese}`)
    })
  })

  it('draws the node’s text, cut, when the code is unknown or one this client does not know', () => {
    show({ kind: 'replica', triedAt: TRIED, error: 'x'.repeat(300), errorCode: 'unknown' })
    show({ kind: 'replica', triedAt: TRIED, error: 'the newer node’s sentence', errorCode: NEWER })
    const [first, second] = screen.getAllByRole('status')
    expect(first?.textContent).toBe(`This team’s node has not been read yet: ${'x'.repeat(200)}…`)
    expect(second?.textContent).toBe('This team’s node has not been read yet: the newer node’s sentence')
  })

  it('says it does not know the reason when it has a code it does not know and no text', () => {
    show({ kind: 'replica', triedAt: TRIED, errorCode: 'unknown' })
    show({ kind: 'replica', triedAt: TRIED, errorCode: NEWER }, 'ja')
    const [first, second] = screen.getAllByRole('status')
    expect(first?.textContent).toBe('This team has not been read yet. The reason is not known.')
    expect(second?.textContent).toBe('このチームは、まだ読めていません。理由は分かりません。')
  })
})
