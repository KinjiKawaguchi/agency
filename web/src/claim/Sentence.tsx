import type { SentencePart } from '../i18n/en/claim'

/** A sentence of the catalog, with the names in it in bold. */
export function Sentence({ parts }: { parts: SentencePart[] }) {
  return (
    <>
      {parts.map((part, index) => (typeof part === 'string' ? part : <b key={index}>{part.strong}</b>))}
    </>
  )
}
