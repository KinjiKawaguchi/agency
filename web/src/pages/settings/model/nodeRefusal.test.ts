import { MAX_NODES, type HomeNodes, type ListedNode } from '@/entities/node/home-node'
import { nodeRefusalOf } from './nodeRefusal'

const SELF = 'https://home.example.com'
const LAB = 'https://lab.example.com'
const kept = (count: number): HomeNodes => ({ self: undefined, others: Array.from({ length: count }, (_, at) => ({ label: `n${at}`, origin: `https://n${at}.example.com` })) })
const listedAs = (isFromNode: boolean): readonly ListedNode[] => [{ label: 'Lab', origin: LAB, isFromNode }]

describe('why a home node is not added', () => {
  it('takes a new one, up to the last place of the list', () => {
    expect(nodeRefusalOf(kept(0), [], LAB, SELF)).toBeUndefined()
    expect(nodeRefusalOf(kept(MAX_NODES - 1), [], LAB, SELF)).toBeUndefined()
  })

  it('refuses the one that is open', () => {
    expect(nodeRefusalOf(kept(0), [], SELF, SELF)).toBe('own')
  })

  it('refuses one that the node lists by itself, and takes one the owner added, whose name changes', () => {
    expect(nodeRefusalOf(kept(0), listedAs(true), LAB, SELF)).toBe('from-node')
    expect(nodeRefusalOf(kept(0), listedAs(false), LAB, SELF)).toBeUndefined()
  })

  it('refuses a new one when the list is full, and still takes a new name for one of the list', () => {
    expect(nodeRefusalOf(kept(MAX_NODES), [], LAB, SELF)).toBe('full')
    expect(nodeRefusalOf(kept(MAX_NODES), [], 'https://n3.example.com', SELF)).toBeUndefined()
  })
})
