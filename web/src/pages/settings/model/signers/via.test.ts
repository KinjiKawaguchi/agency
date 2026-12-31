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

  it('is unknown for a kind this page has no word for, and shows no address', () => {
    expect(viaOf({ via: { kind: 'saml', email: 'alice@acme.example' } })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: 'local' })).toEqual({ kind: 'unknown' })
    expect(viaOf({ via: null })).toEqual({ kind: 'unknown' })
  })

  it('says the kind when the node left its address out, and reads from each kind only the field it has', () => {
    expect(viaOf({ via: { kind: 'access' } })).toEqual({ kind: 'access' })
    expect(viaOf({ via: { kind: 'oidc', subject: '' } })).toEqual({ kind: 'oidc' })
    expect(viaOf({ via: { kind: 'local', email: 'alice@acme.example' } })).toEqual({ kind: 'local' })
    expect(viaOf({ via: { kind: 'access', subject: 'sub-1' } })).toEqual({ kind: 'access' })
  })

  it('prints a hidden or reordering character in what the node names as `?`', () => {
    expect(viaOf({ via: { kind: 'oidc', subject: `a${String.fromCharCode(0x202e)}b` } })).toEqual({ kind: 'oidc', subject: 'a?b' })
  })
})
