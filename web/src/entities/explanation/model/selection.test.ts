import { FROM_RELAY_ABOUT } from '../ui/page/relayWords'
import { newsOf } from './places'
import { MOST_SELECTION, selectionFrom } from './selection'

const position = { left: 12.25, bottom: 88 }
const selection = (text: unknown, placeId = 'cost') => JSON.stringify({ placeId, text, ...position })

describe('text selected in a request page', () => {
  it('keeps the exact plain text when it fits, counting Unicode scalar values', () => {
    const text = '界'.repeat(MOST_SELECTION - 1) + '🌱'
    const json = selection(text)
    expect(selectionFrom(json)).toEqual({ placeId: 'cost', text, ...position })
    expect(newsOf(FROM_RELAY_ABOUT.selection + json)).toEqual({ kind: 'selection', placeId: 'cost', text, ...position })
    expect(selectionFrom(selection('  <b>read as text</b>  '))?.text).toBe('  <b>read as text</b>  ')
  })

  it.each([
    ['empty text', selection(' ')],
    ['a text object', selection({ text: 'cost' })],
    ['an extra key', '{"placeId":"cost","text":"a","left":1,"bottom":2,"other":true}'],
    ['a missing coordinate', '{"placeId":"cost","text":"a","left":1}'],
    ['a string left coordinate', '{"placeId":"cost","text":"a","left":"1","bottom":2}'],
    ['a null bottom coordinate', '{"placeId":"cost","text":"a","left":1,"bottom":null}'],
    ['an infinite left coordinate', '{"placeId":"cost","text":"a","left":1e999,"bottom":2}'],
    ['an infinite bottom coordinate', '{"placeId":"cost","text":"a","left":1,"bottom":-1e999}'],
    ['an array', '["cost","a"]'],
    ['malformed JSON', '{'],
    ['a malformed place ID', selection('cost', 'cost section')],
    ['a null character', selection('a\u0000b')],
    ['a tab', selection('a\tb')],
    ['a newline', selection('a\nb')],
    ['a direction mark', selection('a\u200fb')],
    ['a direction override', selection('a\u202eb')],
    ['a direction isolate', selection('a\u2067b')],
    ['a hidden space', selection('a\u200bb')],
    ['an unpaired surrogate', selection('a\ud800b')],
    ['text over the length limit', selection('🌱'.repeat(MOST_SELECTION + 1))],
    ['an oversized message', selection('a'.repeat(MOST_SELECTION * 3))],
  ])('drops %s', (_name, json) => {
    expect(selectionFrom(json)).toBeUndefined()
    expect(newsOf(FROM_RELAY_ABOUT.selection + json)).toBeUndefined()
  })
})
