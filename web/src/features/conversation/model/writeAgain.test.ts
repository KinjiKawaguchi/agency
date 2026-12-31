import { onWriteAgain, writeAgain } from './writeAgain'

const again = { org: 'acme', team: 'app', talkWith: 'lead', text: 'Stop the release.' }

describe('words that go back into a conversation’s box', () => {
  it('reaches whoever listens, with what was asked, and no one after they stop', () => {
    const heard: string[] = []
    const stop = onWriteAgain((one) => heard.push(one.text) > 0)
    writeAgain(again)
    stop()
    writeAgain({ ...again, text: 'later' })
    expect(heard).toEqual(['Stop the release.'])
  })

  it('says whether a box took them: not without one, and not when the only one is of another conversation', () => {
    expect(writeAgain(again)).toBe(false)
    const stopOther = onWriteAgain(() => false)
    expect(writeAgain(again)).toBe(false)
    const stop = onWriteAgain(() => true)
    const stopLast = onWriteAgain(() => false)
    expect(writeAgain(again)).toBe(true)
    for (const one of [stopOther, stop, stopLast]) one()
  })
})
