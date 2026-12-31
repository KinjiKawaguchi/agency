import { screen, within } from '@testing-library/react'
import { installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The words of the controls in the chat heading and message box, in both languages.

const WORDS = {
  en: { agents: '3 agents', waiting: '1 conversation is waiting for a reply', search: 'Search names and teams', filter: 'Filter', mic: 'Voice input', send: /^Send \((⌘|Ctrl) Enter\)$/ },
  ja: { agents: '3 体', waiting: '返信を待っているチャット 1 件', search: '名前とチームを検索', filter: '絞り込み', mic: '声で入力', send: /^送る（(⌘|Ctrl) Enter）$/ },
} as const

describe.each(['en', 'ja'] as const)('the words of the icons of the talk screen, in %s', (locale) => {
  const words = WORDS[locale]
  let uninstall = (): void => undefined
  afterEach(() => uninstall())

  it('keeps the heading free of totals while each agent keeps its unread pill', async () => {
    const node = createTestNode({ conversations: true, conversationUnread: true, unreadCounts: { lead: 2 } })
    renderApp({ path: '/talk', node, enrolled: true, locale })
    await screen.findByRole('list', { name: locale === 'en' ? 'Agents' : 'エージェント' })
    const head = document.querySelector('.talk-list-head') as HTMLElement
    expect(within(head).queryByRole('list')).toBeNull()
    expect(head).not.toHaveTextContent(words.agents)
    expect(head).not.toHaveTextContent(words.waiting)
    expect(document.querySelector('.talk-unread')).toHaveTextContent('2')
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
