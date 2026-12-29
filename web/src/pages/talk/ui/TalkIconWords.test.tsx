import { screen, within } from '@testing-library/react'
import { installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The icons of the talk screen say their word twice, to the eye that hovers (the title) and to a screen reader (the name): the glossary's words, in both languages. The marks of
// the rows are pinned in TalkPage.test.tsx (their names, in en and ja), the words of the counts' text in the same file; this pins what is left: the titles of the counts, the words of
// the icon buttons of the head and of the box to write, in en and ja.

const WORDS = {
  en: { agents: '3 agents', waiting: '1 conversation is waiting for a reply', search: 'Search names and teams', filter: 'Filter', mic: 'Voice input', send: /^Send \((⌘|Ctrl) Enter\)$/ },
  ja: { agents: '3 体', waiting: '返信を待っているチャット 1 件', search: '名前とチームを検索', filter: '絞り込み', mic: '声で入力', send: /^送る（(⌘|Ctrl) Enter）$/ },
} as const

describe.each(['en', 'ja'] as const)('the words of the icons of the talk screen, in %s', (locale) => {
  const words = WORDS[locale]
  let uninstall = (): void => undefined
  afterEach(() => uninstall())

  it('gives each count its words as the title, and says them to a screen reader beside the number', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale })
    await screen.findByRole('list', { name: locale === 'en' ? 'Agents' : 'エージェント' })
    const counts = [...(document.querySelector('.talk-counts') as HTMLElement).querySelectorAll('li')]
    expect(counts.map((one) => one.getAttribute('title'))).toEqual([words.agents, words.waiting])
    expect(counts.map((one) => one.querySelector('.sr-only')?.textContent)).toEqual([words.agents, words.waiting])
  })

  it('names the search and the filter by their word', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale })
    await screen.findByRole('list', { name: locale === 'en' ? 'Agents' : '\u30a8\u30fc\u30b8\u30a7\u30f3\u30c8' })
    expect(screen.getByRole('button', { name: words.filter })).toHaveAttribute('title', words.filter)
    expect(screen.getByRole('searchbox', { name: words.search })).toBeInTheDocument()
  })

  it('names the mic and the send of the box to write by their word, as the name and as the title', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    window.sessionStorage.clear()
    window.localStorage.clear()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true, locale })
    const mic = await screen.findByRole('button', { name: words.mic })
    expect(mic).toHaveAttribute('title', words.mic)
    const send = screen.getByRole('button', { name: words.send })
    expect(send.getAttribute('title')).toMatch(words.send)
    expect(within(send).queryByText(/./)).toBeNull()
  })
})
