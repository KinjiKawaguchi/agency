import { requestKeysIn } from './requestMentions'

describe('a request named in a message', () => {
  it('recognizes the client’s explicit addresses, once apiece', () => {
    expect([...requestKeysIn('See /desk?item=a:t:r1 and [this](/desk?item=a%3At%3Ar2)\n/desk?item=a:t:r1')]).toEqual(['a:t:r1', 'a:t:r2'])
  })

  it.each(['Which option?', 'a:t:r1', 'https://example.org/desk?item=a:t:r1', 'https://example.org/(/desk?item=a:t:r1)', '//example.org/desk?item=a:t:r1', '/else/desk?item=a:t:r1', '/desk?item=a:t:r1&item=a:t:r2', '/desk?item=a:t:r1#extra', '[outside](https://example.org/desk?item=a:t:r1)'])('does not suggest a destination from %s', (text) => {
    expect(requestKeysIn(text).size).toBe(0)
  })
})
