import { piecesOf } from '../../model/conditions'

/** A text with the words that were searched marked. */
export function Marked({ text, query }: { text: string; query: string }) {
  return (
    <>
      {piecesOf(text, query).map((piece, index) =>
        piece.isMatch ? <mark key={index}>{piece.text}</mark> : <span key={index}>{piece.text}</span>,
      )}
    </>
  )
}
