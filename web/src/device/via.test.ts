import { viaOf } from './via'

describe('how a request reached the node', () => {
  it('is what the node wrote: Access with the sign-in’s email, the identity provider with its subject, or a local request', () => {
    expect(viaOf({ via: { kind: 'access', email: 'alice@acme.example' } })).toEqual({ kind: 'access', email: 'alice@acme.example' })
    expect(viaOf({ via: { kind: 'oidc', subject: 'sub-1' } })).toEqual({ kind: 'oidc', subject: 'sub-1' })
    expect(viaOf({ via: { kind: 'local' } })).toEqual({ kind: 'local' })
  })

  it('is not recorded for a request kept before the node wrote it, and never a guess', () => {
    expect(viaOf({})).toEqual({ kind: 'notRecorded' })
  })

  it('is unknown for a kind this page has no word for, or one with its address left out, and shows no address', () => {
    expect(viaOf({ via: { kind: 'saml', email: 'alice@acme.example' } })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: { kind: 'access' } })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: { kind: 'oidc', subject: '' } })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: 'local' })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: null })).toEqual({ kind: 'unknown' })
  })

  it('prints a hidden or reordering character in what the node names as `?`', () => {
    expect(viaOf({ via: { kind: 'oidc', subject: `a${String.fromCharCode(0x202e)}b` } })).toEqual({ kind: 'oidc', subject: 'a?b' })
  })
})
