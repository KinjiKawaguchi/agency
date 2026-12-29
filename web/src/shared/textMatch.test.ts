import { foldText, wordsOf } from './textMatch'

describe('text as a search reads it', () => {
  it.each([
    ['ＤＥＶ', 'dev'],
    ['ワタナベ', 'わたなべ'],
    ['ﾜﾀﾅﾍﾞ', 'わたなべ'],
    ['ァヶ', 'ぁゖ'],
  ])('reads %s as %s', (typed, read) => expect(foldText(typed)).toBe(read))

  it('leaves kanji and the long vowel mark as they are', () => expect(foldText('開発センター')).toBe('開発せんたー'))

  it('splits at any space, the full-width one too, and gives no word for an empty field', () => {
    expect(wordsOf('  Alice　DEV ')).toEqual(['alice', 'dev'])
    expect(wordsOf(' 　')).toEqual([])
  })
})
