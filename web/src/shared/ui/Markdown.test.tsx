import { render, screen } from '@testing-library/react'
import { Markdown } from './Markdown'

describe('Markdown', () => {
  it('shows raw HTML as text instead of interpreting it', () => {
    const { container } = render(<Markdown source={'<img src="x" onerror="alert(1)">\n\n<script>alert(2)</script>'} />)
    expect(container.querySelector('img')).toBeNull()
    expect(container.querySelector('script')).toBeNull()
  })

  it('shows a link as its words and its full address, as text and never as a link', () => {
    const { container } = render(<Markdown source="[Sign in to Access](https://evil.example/a/very/long/path?token=abc#frag)" />)
    expect(screen.queryByRole('link')).toBeNull()
    expect(container.querySelector('a')).toBeNull()
    expect(container).toHaveTextContent('Sign in to Access (https://evil.example/a/very/long/path?token=abc#frag)')
  })

  it('keeps the words of a link from reversing its address: the words and the address are each isolated, the address left to right', () => {
    const rlo = String.fromCharCode(0x202e)
    const { container } = render(<Markdown source={`[docs${rlo}](https://example.com/docs)\n\n![chart${rlo}](https://example.com/p.png)`} />)
    const links = [...container.querySelectorAll('.md-link')]
    expect(links).toHaveLength(2)
    for (const link of links) {
      expect(link.querySelectorAll('bdi')).toHaveLength(2)
      expect(link.querySelector('bdi.md-address')).toHaveAttribute('dir', 'ltr')
      expect(link.firstElementChild?.tagName).toBe('BDI')
      expect(link.firstElementChild).not.toHaveClass('md-address')
    }
  })

  it('shows a bare address once, as text', () => {
    const { container } = render(<Markdown source="See https://example.com/docs for it." />)
    expect(container.querySelector('a')).toBeNull()
    expect(container.textContent?.match(/https:\/\/example\.com\/docs/g)).toHaveLength(1)
  })

  it('shows the address of a link whose words are marked up', () => {
    const { container } = render(<Markdown source="[**docs** page](https://example.com/docs)" />)
    expect(container).toHaveTextContent('docs page (https://example.com/docs)')
    expect(container.querySelector('strong')).toHaveTextContent('docs')
  })

  it('shows an address that is a mail address, and one the words repeat, once', () => {
    const { container } = render(<Markdown source={'[ask](mailto:a@example.com)\n\n[https://example.com/x](https://example.com/x)'} />)
    expect(container.querySelector('a')).toBeNull()
    expect(container).toHaveTextContent('ask (mailto:a@example.com)')
    expect(container.textContent?.match(/https:\/\/example\.com\/x/g)).toHaveLength(1)
  })

  it('drops links with an unsafe scheme and keeps their words', () => {
    const { container } = render(<Markdown source={'[click](javascript:alert(1))\n\n[data](data:text/html;base64,AAAA)'} />)
    expect(container.querySelector('a')).toBeNull()
    expect(container).toHaveTextContent('click')
    expect(container.textContent ?? '').not.toMatch(/javascript:|data:text/i)
  })

  it('never shows a character that reorders a line: in an address it is encoded, in an image’s description it is a ?', () => {
    const rlo = String.fromCharCode(0x202e)
    const { container } = render(<Markdown source={`[go](https://example.com/${rlo}gpj.exe)\n\n![a${rlo}b](https://example.com/p.png)`} />)
    expect(container.textContent ?? '').not.toContain(rlo)
    expect(container).toHaveTextContent('https://example.com/%E2%80%AEgpj.exe')
    expect(container).toHaveTextContent('a?b (https://example.com/p.png)')
  })

  describe('a character that hides or reorders text', () => {
    const rlo = String.fromCharCode(0x202e)
    const zeroWidth = String.fromCharCode(0x200b)
    const joiner = String.fromCharCode(0x200d)

    it('is shown as ? in a heading, a list item, a link’s words and plain text, so that none of them can be reordered or hidden', () => {
      const source = `# Plan${rlo}A\n\n- first${zeroWidth}item\n\n[go${rlo}](https://example.com/x)\n\nplain${zeroWidth}text`
      const { container } = render(<Markdown source={source} />)
      expect(screen.getByRole('heading', { level: 3 })).toHaveTextContent('Plan?A')
      expect(screen.getByRole('listitem')).toHaveTextContent('first?item')
      expect(container).toHaveTextContent('go? (https://example.com/x)')
      expect(container).toHaveTextContent('plain?text')
      expect(container.textContent ?? '').not.toContain(rlo)
      expect(container.textContent ?? '').not.toContain(zeroWidth)
    })

    it('is shown as ? in a code block, which keeps its line breaks and tabs and drops nothing', () => {
      const { container } = render(<Markdown source={`\`\`\`\na${rlo}b\n\tc${zeroWidth}d\n\`\`\`\n\nand \`in${rlo}line\``} />)
      expect(container.querySelector('pre code')?.textContent).toBe('a?b\n\tc?d\n')
      expect(container.querySelector('p code')?.textContent).toBe('in?line')
    })

    it('leaves a joiner of a script or an emoji as written', () => {
      const { container } = render(<Markdown source={`family\u{1F469}${joiner}\u{1F467}`} />)
      expect(container.textContent).toContain(joiner)
    })
  })

  it('starts headings at level 3 so the document title stays the only level 2', () => {
    render(<Markdown source={'# One\n\n## Two'} />)
    expect(screen.getByRole('heading', { level: 3, name: 'One' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 4, name: 'Two' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 1 })).toBeNull()
  })
})
