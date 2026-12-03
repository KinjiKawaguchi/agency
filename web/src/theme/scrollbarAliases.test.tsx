import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { render } from '@testing-library/react'
import { Markdown } from '../markdown/Markdown'

// Initial-script panes use their existing classes instead of adding pane-scroll to that script.
// Keep the CSS aliases tied to the elements they style, including each inbox item variant.
const MARKUP = [
  ['subnav', 'app/ShellTop.tsx', 'nav'],
  ['tray', 'outbox/SendingTray.tsx', 'section'],
  ['desk-pile', 'desk/DeskPage.tsx', 'div'],
  ['inbox-item', 'desk/inbox/InboxItem.tsx', 'article'],
  ['inbox-item', 'desk/inbox/SignDetail.tsx', 'article'],
  ['inbox-item', 'desk/inbox/InboxSkeleton.tsx', 'div'],
  ['inbox-act', 'desk/inbox/InboxItem.tsx', 'div'],
  ['inbox-others', 'desk/inbox/InboxItem.tsx', 'p'],
  ['inbox-cmd', 'desk/inbox/SignDetail.tsx', 'div'],
  ['inbox-sheet', 'desk/inbox/DecideSheet.tsx', 'div'],
  ['inbox-exp-scroll', 'desk/inbox/explanation/PartViews.tsx', 'div'],
] as const
const MARKDOWN = ['.md pre', '.md-table'] as const
const source = (file: string): string => readFileSync(join(process.cwd(), 'src', file), 'utf8')

// These classes are literal JSX attributes. Test tokens, so inbox-item-head cannot stand in for inbox-item.
function classesOn(file: string, tag: string): readonly string[] {
  const attributes = source(file).matchAll(new RegExp(`<${tag}\\b[^>]*\\bclassName="([^"]*)"`, 'g'))
  return [...attributes].flatMap((match) => match[1]!.split(/\s+/))
}

describe('shared scrollbar aliases', () => {
  it('accounts for every alias in the shared pane rule', () => {
    const rule = source('theme/base.css').match(/:is\(([^)]+)\)\s*\{\s*--scroll-thumb:\s*transparent;/)
    expect(rule, 'the shared pane selector list exists').not.toBeNull()
    const expected = ['.pane-scroll', ...new Set(MARKUP.map(([name]) => `.${name}`)), ...MARKDOWN]
    expect(rule![1]!.split(',').map((selector) => selector.trim()).toSorted()).toEqual(expected.toSorted())
  })

  it.each(MARKUP)('.%s remains on its scrolling element in %s (%s)', (name, file, tag) => {
    expect(classesOn(file, tag), `${file}: ${tag} retains the .${name} scrollbar alias`).toContain(name)
  })

  it.each(MARKDOWN)('%s selects rendered Markdown content', (selector) => {
    const { container } = render(<Markdown source={'```\nlong code\n```\n\n| Name | Value |\n| --- | --- |\n| example | 1 |'} />)
    expect(container.querySelector(selector), `${selector} retains its scrollbar alias`).not.toBeNull()
  })
})
