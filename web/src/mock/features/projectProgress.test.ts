import { createMockNode } from '../node'

const get = (node: ReturnType<typeof createMockNode>, path: string) => node.handle(new Request(`http://mock.local${path}`))
const now = new Date('2026-11-25T12:00:00Z')
type Answer = { projects: Array<{ doneIn24Hours: number; doneCounts?: number[] }> }

const capabilities = async (node: ReturnType<typeof createMockNode>) => ((await (await get(node, '/api/about')).json()) as { capabilities: string[] }).capabilities
const answerOf = async (node: ReturnType<typeof createMockNode>) => (await (await get(node, '/api/orgs/acme/progress/projects')).json()) as Answer

describe('the mock node’s progress by project', () => {
  it('gives each project’s done tasks by window, adding up to its count of the day, and lists the capability, on a node that counts them', async () => {
    const node = createMockNode({ projectProgress: true, projectDoneWindows: true, now })
    expect(await capabilities(node)).toEqual(expect.arrayContaining(['projectProgress', 'projectDoneWindows']))
    const { projects } = await answerOf(node)
    expect(projects.length).toBeGreaterThan(0)
    for (const one of projects) expect((one.doneCounts ?? []).reduce((sum, count) => sum + count, 0)).toBe(one.doneIn24Hours)
  })

  it('gives no `doneCounts`, and lists no such capability, on a node that does not', async () => {
    const node = createMockNode({ projectProgress: true, now })
    expect(await capabilities(node)).not.toContain('projectDoneWindows')
    for (const one of (await answerOf(node)).projects) expect(one).not.toHaveProperty('doneCounts')
  })
})
