import { createContext, useContext, type ReactNode } from 'react'
import { linkPieces } from './linkPieces'
import './links.css'

const LinksContext = createContext(true)

/** A frame in which no authored text is a link: what a plugin answers is drawn as text and nothing else ("Plugins" in docs/protocol.md). */
export function WithoutLinks({ children }: { children: ReactNode }) {
  return <LinksContext.Provider value={false}>{children}</LinksContext.Provider>
}

/**
 * Plain text an author wrote, exactly as written, with the web addresses in it that may be opened (`openableUrl`) made links. A link opens in a new tab of the
 * reader's browser, with no opener and no referrer, and its words are its address, so it cannot read as another. The text stays selectable. The one way the web
 * makes a link of authored text: the guard of the explanation allows no other.
 */
export function LinkedText({ text }: { text: string }) {
  const isLinked = useContext(LinksContext)
  if (!isLinked) return <>{text}</>
  return (
    <>
      {linkPieces(text).map((piece, index) =>
        piece.href === undefined ? (
          piece.text
        ) : (
          <a key={index} className="authored-link" href={piece.href} target="_blank" rel="noopener noreferrer">
            {piece.text}
          </a>
        ),
      )}
    </>
  )
}
