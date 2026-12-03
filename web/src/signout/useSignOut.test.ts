import type { About } from '../api/clientApi'
import { SIGN_OUT_PATH as ACCESS_SIGN_OUT } from '../claim/signOut'
import { signOutOf } from './useSignOut'

const about = (capabilities: string[], signOut?: string): About => ({
  node: '0.4.0',
  contracts: { federation: [1], signedText: [1], runtime: [1], clientApi: { current: 1, oldest: 1 } },
  capabilities,
  ...(signOut === undefined ? {} : { signOut }),
})

describe('where a person signs out', () => {
  it('is the path of Access toward a node that does not list the capability, since it cannot say', () => {
    expect(signOutOf(about([]))).toEqual({ status: 'at', href: ACCESS_SIGN_OUT })
  })

  it('is none toward a node that lists the capability and gives no place', () => {
    expect(signOutOf(about(['signOut']))).toEqual({ status: 'none' })
  })

  it.each(['/cdn-cgi/access/logout', 'https://login.example.com/logout?next=%2F'])('is the place a node that lists the capability gives: %s', (place) => {
    expect(signOutOf(about(['signOut'], place))).toEqual({ status: 'at', href: place })
  })

  it.each(['', 'javascript:alert(1)', 'http://login.example.com/logout', '//elsewhere.example', '/\\elsewhere.example', 'logout', 'https://', '/a\nb', 'https:// x'])('is none for a place it will not follow: %j', (place) => {
    expect(signOutOf(about(['signOut'], place))).toEqual({ status: 'none' })
  })

  it('does not take the place of a node that does not list the capability', () => {
    expect(signOutOf(about([], 'https://login.example.com/logout'))).toEqual({ status: 'at', href: ACCESS_SIGN_OUT })
  })
})
