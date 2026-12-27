import { onWriteAgain, writeAgain } from './writeAgain'

const again = { org: 'acme', team: 'app', talkWith: 'lead', text: 'Stop the release.' }

describe('words that go back into a conversation’s box', () => {
  it('reaches whoever listens, with what was asked, and no one after they stop', () => {
    const heard: string[] = []
    const stop = onWriteAgain((one) => heard.push(one.text))
    writeAgain(again)
    stop()
    writeAgain({ ...again, text: 'later' })
    expect(heard).toEqual(['Stop the release.'])
  })
})
