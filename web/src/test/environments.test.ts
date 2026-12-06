// A test of logic (.test.ts) runs in plain Node and a test of a screen (.test.tsx) in jsdom, as vitest.config.ts sets. A page costs about a third of a second to make for each file,
// so a change that gives every test one again makes the suite slower without failing any other test; this one fails then.
describe('the environment a test file runs in', () => {
  it('has no page in a test of logic', () => {
    expect(typeof document).toBe('undefined')
    expect(typeof window).toBe('undefined')
  })
})
