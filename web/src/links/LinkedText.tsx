import { linkPieces } from './linkPieces'
import './links.css'

/**
 * Plain text an author wrote, exactly as written, with the web addresses in it that may be opened (`openableUrl`) made links. A link opens in a new tab of the
 * reader's browser, with no opener and no referrer, and its words are its address, so it cannot read as another. The text stays selectable. The one way the web
 * makes a link of authored text: the guard of the explanation allows no other.
 */
export function LinkedText({ text }: { text: string }) {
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
