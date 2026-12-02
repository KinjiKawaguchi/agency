import { ja } from '.'

describe('the teams that cannot be read, in Japanese', () => {
  it('names one, two and three teams on the waiting-requests line of a person', () => {
    const line = ja.unitPerson.now.waiting.teamsUnread
    expect(line(['App'])).toBe('App は、まだ読めません。そこで待っているリクエストは分かりません。')
    expect(line(['App', 'Web'])).toBe('App、Web は、まだ読めません。そこで待っているリクエストは分かりません。')
    expect(line(['App', 'Web', 'Lab'])).toBe('App、Web、Lab は、まだ読めません。そこで待っているリクエストは分かりません。')
  })

  it('names one, two and three teams on the feed of what happened in a unit', () => {
    const line = ja.unitState.flow.unread
    expect(line(['App'])).toBe('Appの出来事は、まだ読めません。')
    expect(line(['App', 'Web'])).toBe('App、Webの出来事は、まだ読めません。')
    expect(line(['App', 'Web', 'Lab'])).toBe('App、Web、Labの出来事は、まだ読めません。')
  })
})
