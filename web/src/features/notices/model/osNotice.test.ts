// @vitest-environment jsdom
import { QueryClient } from '@tanstack/react-query'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { installFakeNotification, setPageVisibility, type FakeNotifications } from '@/test/fakeNotification'
import { isOsNoticeOn } from '@/shared/osChoice'
import { navigationOf, readChartOf, shouldTellOs, showOsNotice } from './osNotice'

describe('how a notice reaches the operating system', () => {
  let fake: FakeNotifications
  beforeEach(() => {
    fake = installFakeNotification('granted')
    window.localStorage.setItem('agency.osNotices', 'on')
    setPageVisibility('hidden')
  })
  afterEach(() => {
    fake.restore()
    setPageVisibility('visible')
  })

  it('tells the operating system only when the viewer asked, the browser allows it, and the page is hidden', () => {
    expect(shouldTellOs()).toBe(true)
    setPageVisibility('visible')
    expect(shouldTellOs()).toBe(false)
    setPageVisibility('hidden')
    fake.setPermission('denied')
    expect(shouldTellOs()).toBe(false)
    fake.setPermission('granted')
    window.localStorage.removeItem('agency.osNotices')
    expect(shouldTellOs()).toBe(false)
    expect(isOsNoticeOn()).toBe(false)
  })

  it('opens one request on the desk by its key, a team’s unit at the tab its page opens on, which has the blocked work, and every other target by its page', () => {
    const unread = () => undefined
    expect(navigationOf({ to: '/desk', item: 'acme:app:r-1' }, unread)).toEqual({ to: '/desk', search: { item: 'acme:app:r-1' } })
    expect(navigationOf({ to: '/desk' }, unread)).toEqual({ to: '/desk' })
    expect(navigationOf({ to: '/org', org: 'acme', unit: 'app' }, unread)).toEqual({ to: '/org/{-$org}/{-$unit}', params: { org: 'acme', unit: 'app' }, search: {} })
    expect(navigationOf({ to: '/devices' }, unread)).toEqual({ to: '/devices' })
    expect(navigationOf({ to: '/talk' }, unread)).toEqual({ to: '/talk' })
  })

  describe('a press on the notice of one participant who waits', () => {
    const conversation = { org: 'acme', team: 'app', talkWith: 'lead' }
    const target = { to: '/talk', conversation, member: { org: 'acme', id: 'app-lead' } } as const
    const talk = { to: '/talk/$org/$team/$talkWith', params: conversation }
    const chart = (...members: OrgChart['members']): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units: [], members })
    const lead: OrgChart['members'][number] = { id: 'app-lead', label: 'App lead', kind: 'agent', unit: 'app', heads: [] }
    /** A client that has read `read` as acme's chart, by the query the org page reads it with. */
    const clientWith = (read: OrgChart) => {
      const client = new QueryClient()
      client.setQueryData(orgChartQuery(createApiClient(() => Promise.reject(new Error('not asked'))), 'acme').queryKey, read)
      return client
    }

    it('opens their own page where the chart that was read has them', () => {
      expect(navigationOf(target, readChartOf(clientWith(chart(lead))))).toEqual({ to: '/org/{-$org}/{-$unit}', params: { org: 'acme', unit: 'app' }, search: { person: 'app-lead' } })
    })

    it('opens their page for a member of no unit too', () => {
      const { unit: _, ...atTop } = lead
      expect(navigationOf(target, readChartOf(clientWith(chart(atTop))))).toEqual({ to: '/org/{-$org}/{-$unit}', params: { org: 'acme', unit: undefined }, search: { person: 'app-lead' } })
    })

    it('opens their conversation where the chart has no such member, and where the chart was not read', () => {
      expect(navigationOf(target, readChartOf(clientWith(chart())))).toEqual(talk)
      expect(navigationOf(target, readChartOf(new QueryClient()))).toEqual(talk)
      expect(navigationOf({ to: '/talk', conversation }, readChartOf(clientWith(chart(lead))))).toEqual(talk)
    })

    it('opens the conversations where their team gives none and the chart was not read', () => {
      expect(navigationOf({ to: '/talk', member: target.member }, readChartOf(new QueryClient()))).toEqual({ to: '/talk' })
    })
  })

  it('says the notice in its own words under the app’s name, and opens its target when it is clicked', () => {
    const opened: unknown[] = []
    const focus = vi.spyOn(window, 'focus').mockImplementation(() => undefined)
    showOsNotice({ tone: 'info', message: 'A request waits for you: Plan (app).', plain: 'A request is waiting for you', target: { to: '/desk', item: 'acme:app:r-1' } }, 'Agency', (target) => opened.push(target), { isTitleShown: true })
    expect(fake.shown[0]?.title).toBe('Agency')
    expect(fake.shown[0]?.options?.body).toBe('A request waits for you: Plan (app).')
    fake.shown[0]?.onclick?.()
    expect(focus).toHaveBeenCalled()
    expect(fake.shown[0]?.closed).toBe(true)
    expect(opened).toEqual([{ to: '/desk', item: 'acme:app:r-1' }])
  })

  it('says the words with no title when titles may not leave the page, and the words with the title when they may', () => {
    const notice = { tone: 'info' as const, message: 'A request waits for you: Plan (app).', plain: 'A request is waiting for you', target: { to: '/desk' as const } }
    showOsNotice(notice, 'Agency', () => undefined, { isTitleShown: false })
    showOsNotice(notice, 'Agency', () => undefined, { isTitleShown: true })
    expect(fake.shown.map((one) => one.options?.body)).toEqual(['A request is waiting for you', 'A request waits for you: Plan (app).'])
  })

  it('gives the browser the tag of the notice, and none when the notice has none', () => {
    showOsNotice({ tone: 'info', message: 'a', plain: 'a', target: { to: '/desk' }, tag: 'request/acme/app/r-1' }, 'Agency', () => undefined, { isTitleShown: true })
    showOsNotice({ tone: 'info', message: 'b', plain: 'b', target: { to: '/desk' } }, 'Agency', () => undefined, { isTitleShown: true })
    expect(fake.shown[0]?.options?.tag).toBe('request/acme/app/r-1')
    expect(fake.shown[1]?.options).not.toHaveProperty('tag')
  })

  it('does not fail the page when the browser cannot make a notification from it', () => {
    Object.defineProperty(globalThis, 'Notification', {
      value: class {
        static permission = 'granted'
        constructor() {
          throw new TypeError('Illegal constructor')
        }
      },
      configurable: true,
      writable: true,
    })
    expect(() => showOsNotice({ tone: 'info', message: 'x', plain: 'x', target: { to: '/desk' } }, 'Agency', () => undefined, { isTitleShown: true })).not.toThrow()
  })
})
