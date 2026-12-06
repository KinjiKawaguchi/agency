import { maxWorkersOf } from './maxWorkers'

describe('how many workers the tests of the client run in', () => {
  it('takes the number the environment asks for, whatever the machine has', () => {
    expect(maxWorkersOf('3', 32)).toBe(3)
    expect(maxWorkersOf('12', 4)).toBe(12)
    expect(maxWorkersOf('1', 32)).toBe(1)
  })

  it.each(['', '0', '-2', '3.5', 'many', '8 workers', ' ', 'NaN', 'Infinity'])('ignores a request that is not one whole number above zero: %j', (asked) => {
    expect(maxWorkersOf(asked, 32)).toBe(8)
  })

  it('is eight on a machine that shows more cores than that, because the container it runs in may hold fewer than it shows', () => {
    expect(maxWorkersOf(undefined, 32)).toBe(8)
    expect(maxWorkersOf(undefined, 128)).toBe(8)
    expect(maxWorkersOf(undefined, 9)).toBe(8)
  })

  it('is the cores of a machine that has eight or fewer', () => {
    expect(maxWorkersOf(undefined, 8)).toBe(8)
    expect(maxWorkersOf(undefined, 4)).toBe(4)
    expect(maxWorkersOf(undefined, 1)).toBe(1)
  })
})
