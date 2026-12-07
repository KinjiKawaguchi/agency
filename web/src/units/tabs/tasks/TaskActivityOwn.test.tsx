// A test an implementation pull request adds of its own, beside the criteria of its issue (agency#1747).
describe('a test of its own', () => {
  it('is not held by the criteria of the issue', () => {
    expect([1, 2].length).toBe(2)
  })
})
