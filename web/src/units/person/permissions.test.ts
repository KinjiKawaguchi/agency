import { permissionItems } from './permissions'

describe('the permission items on the page of a member', () => {
  it('are, for an agent, what it decides, signs and reads, in the mock’s order', () => {
    expect(permissionItems({ kind: 'agent', isViewer: false, isRootNode: false })).toEqual(['decides', 'signs', 'reads'])
    expect(permissionItems({ kind: 'agent', isViewer: true, isRootNode: true })).toEqual(['decides', 'signs', 'reads'])
  })

  it('are, for a person, only what they decide: their role and what they read wait for the node to say it (#1953)', () => {
    expect(permissionItems({ kind: 'person', isViewer: false, isRootNode: false })).toEqual(['decides'])
    expect(permissionItems({ kind: 'person', isViewer: false, isRootNode: true })).toEqual(['decides'])
  })

  it('add the org changes of the root key only on the viewer’s own page, on the node that holds the root', () => {
    expect(permissionItems({ kind: 'person', isViewer: true, isRootNode: true })).toEqual(['decides', 'orgChanges'])
    expect(permissionItems({ kind: 'person', isViewer: true, isRootNode: false })).toEqual(['decides'])
  })
})
