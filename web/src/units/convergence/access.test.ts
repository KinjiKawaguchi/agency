import type { About, Me } from '../../api/clientApi'
import { showsConvergence } from './access'

const owner = { account: { id: 'alice', label: 'Alice', fingerprint: 'c0ffee' }, orgs: [] } as unknown as Me
const guest = { ...owner, guest: { member: 'dave', org: 'acme' } } as unknown as Me
const aboutWith = (capabilities: string[]) => ({ capabilities }) as unknown as About

describe('who is shown the versions of the org’s definition', () => {
  it('is the node’s owner, on a node that lists the capability', () => {
    expect(showsConvergence(owner, aboutWith(['orgChart', 'convergence']))).toBe(true)
  })

  it('is not a hosted member, though the node lists the capability: the route is the owner’s alone', () => {
    expect(showsConvergence(guest, aboutWith(['orgChart', 'convergence']))).toBe(false)
  })

  it('is no one on a node that does not list the capability', () => {
    expect(showsConvergence(owner, aboutWith(['orgChart']))).toBe(false)
  })
})
