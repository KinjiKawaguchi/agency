/** Text as a search reads it: full and half width, capitals, and hiragana and katakana are one. */
export const foldText = (text: string): string =>
  text
    .normalize('NFKC')
    .toLocaleLowerCase()
    .replace(/[\u30a1-\u30f6]/g, (kana) => String.fromCharCode(kana.charCodeAt(0) - 0x60))

/** The words typed in a search, folded, in their order; none for an empty field. */
export const wordsOf = (query: string): string[] => foldText(query).split(/\s+/).filter((word) => word !== '')
