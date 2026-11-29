import { Children, isValidElement, type ReactNode } from 'react'
import ReactMarkdown, { type Components } from 'react-markdown'
import remarkGfm from 'remark-gfm'
import { printable, printableText } from '../shared/printable'
import './markdown.css'

/** The document title is an h2, so the body's own headings start at h3 and never repeat it. */
const DEMOTED: Components = {
  h1: ({ node: _node, ...props }) => <h3 {...props} />,
  h2: ({ node: _node, ...props }) => <h4 {...props} />,
  h3: ({ node: _node, ...props }) => <h5 {...props} />,
  h4: ({ node: _node, ...props }) => <h6 {...props} />,
  h5: ({ node: _node, ...props }) => <h6 {...props} />,
  h6: ({ node: _node, ...props }) => <h6 {...props} />,
}

interface Tree {
  value?: string
  children?: Tree[]
}

/**
 * Says every character that hides or reorders text, in the text of any node (a heading, a list item, a link's words, a code block), as `?`: line breaks
 * and tabs stay, so a code block still shows what was written and nothing in it is dropped. An address is not text of the tree and stays as the parser
 * encoded it, which is more faithful than a `?`. (A remark plugin changes the tree it is given, which is the pipeline's own and made for this call.)
 */
function remarkPrintable() {
  const visit = (node: Tree): void => {
    if (typeof node.value === 'string') node.value = printableText(node.value)
    node.children?.forEach(visit)
  }
  return visit
}

/** The text a node of the rendered Markdown holds, without its marks. */
function textOf(node: ReactNode): string {
  return Children.toArray(node)
    .map((child) => (typeof child === 'string' || typeof child === 'number' ? String(child) : isValidElement<{ children?: ReactNode }>(child) ? textOf(child.props.children) : ''))
    .join('')
}

/**
 * A link in text an agent wrote is shown as its words and, when they differ, its full address as plain text, never as a link. The words of a link
 * are the agent's to choose, so they can say one place while the address goes to another (a page made to look like the sign-in); shown in full,
 * the address is read before it is used, and copied on purpose. An address with an unsafe scheme is dropped by the renderer and only the words stay.
 */
function Address({ href, children }: { href: string | undefined; children?: ReactNode }) {
  // The parser has percent-encoded every character of an address that is not plain ASCII, so a character that hides or reorders text cannot be in it.
  const address = href ?? '' /* stand-in-ok(optional): a link the renderer left with no address (an unsafe scheme) shows only its words */
  const isShown = address !== '' && textOf(children).trim() !== address
  return (
    <span className="md-link">
      <bdi>{children}</bdi>
      {isShown ? <Shown address={address} /> : null}
    </span>
  )
}

/**
 * The address, after the words. The words are the agent's and can hold a character that reverses the text after it (a right-to-left override with
 * no end), so they are isolated in a `bdi` and cannot reach the address; the address is read left to right in an isolate of its own.
 */
function Shown({ address }: { address: string }) {
  return (
    <>
      {' '}
      <bdi className="md-address" dir="ltr">
        ({address})
      </bdi>
    </>
  )
}

/** An image is never fetched from an address an agent chose: it is shown as its description and its full address, like a link. */
function ImageAddress({ src, alt }: { src: string | undefined; alt: string | undefined }) {
  const address = src ?? '' /* stand-in-ok(optional): an image with no address shows only its description */
  return (
    <span className="md-link">
      <bdi>{printable(alt ?? '' /* stand-in-ok(optional): an image with no description shows only its address */)}</bdi>
      {address === '' ? null : <Shown address={address} />}
    </span>
  )
}

/**
 * Renders a body that an agent wrote (a proposal's document, an agent's reply). Raw HTML in the source is never interpreted (react-markdown escapes
 * it and no HTML plugin is installed), unsafe link schemes such as `javascript:` are dropped, and a link or an image is shown with its full address as
 * text, not as something to click or load, and a character that hides or reorders text is shown as `?` wherever the text is (`remarkPrintable`).
 */
export function Markdown({ source }: { source: string }) {
  return (
    <div className="md">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkPrintable]}
        components={{
          ...DEMOTED,
          a: ({ node: _node, href, children }) => <Address href={href}>{children}</Address>,
          img: ({ node: _node, src, alt }) => <ImageAddress src={typeof src === 'string' ? src : undefined} alt={alt} />,
          table: ({ node: _node, ...props }) => (
            <div className="md-table">
              <table {...props} />
            </div>
          ),
        }}
      >
        {source}
      </ReactMarkdown>
    </div>
  )
}
