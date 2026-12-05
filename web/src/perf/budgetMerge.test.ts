// Every pull request that adds a chunk or raises its limit edits the budget. The limits are one to a file so that two such
// pull requests never edit the same lines, and git merges them without a conflict. This test does it with git: for every pair of
// limits in web/budget/, one branch raises the first, another raises the second, and the two are merged.
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { readBudgetFiles } from '../../scripts/budgetFiles'

const GIT = ['-c', 'user.name=budget-test', '-c', 'user.email=budget-test@example.test', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null']
const ENV = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1', GIT_TERMINAL_PROMPT: '0' }

const git = (repo: string, ...args: string[]): string => execFileSync('git', [...GIT, ...args], { cwd: repo, env: ENV, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })

/** Whether git merges the two branches without a conflict, and what the merged file says, without touching the work tree. */
function mergeOf(repo: string, one: string, other: string, path: string): { clean: boolean; text: string } {
  try {
    const tree = git(repo, 'merge-tree', '--write-tree', '--no-messages', one, other).trim()
    return { clean: true, text: git(repo, 'show', `${tree}:${path}`) }
  } catch {
    return { clean: false, text: '' }
  }
}

/** A repository whose first commit holds `files`, and one branch for each path in `raise`, where that file's number is one more. */
function repoWithBranches(files: Record<string, string>, raise: readonly string[]): { repo: string; branches: Map<string, string> } {
  const repo = mkdtempSync(join(tmpdir(), 'budget-merge-'))
  git(repo, 'init', '-q', '-b', 'main')
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo, path)), { recursive: true })
    writeFileSync(join(repo, path), text)
  }
  git(repo, 'add', '.')
  git(repo, 'commit', '-q', '-m', 'the budget')
  const branches = new Map<string, string>()
  for (const [at, path] of raise.entries()) {
    const branch = `raise-${at}`
    git(repo, 'switch', '-q', '-c', branch, 'main')
    writeFileSync(join(repo, path), files[path]!.replace(/\d+/, (n) => String(Number(n) + 100)))
    git(repo, 'commit', '-q', '-a', '-m', `raise ${path}`)
    branches.set(path, branch)
  }
  return { repo, branches }
}

const real = readBudgetFiles(join(process.cwd(), 'budget'))
const paths = Object.keys(real).sort()
const pairs = paths.flatMap((one, at) => paths.slice(at + 1).map((other) => [one, other] as const))

describe('two pull requests that raise different limits of web/budget', () => {
  let repo = ''
  let branches = new Map<string, string>()
  beforeAll(() => {
    const made = repoWithBranches(Object.fromEntries(paths.map((path) => [`budget/${path}`, real[path]!])), paths.map((path) => `budget/${path}`))
    repo = made.repo
    branches = made.branches
  }, 60_000)
  afterAll(() => rmSync(repo, { recursive: true, force: true }))

  it('has a pair of limits to try, and a branch for each limit', () => {
    expect(pairs.length).toBeGreaterThan(30)
    expect(branches.size).toBe(paths.length)
  })

  it('merge without a conflict, whichever two limits they are, and the merge keeps both raises', () => {
    const failed: string[] = []
    for (const [one, other] of pairs) {
      const merged = mergeOf(repo, branches.get(`budget/${one}`)!, branches.get(`budget/${other}`)!, `budget/${one}`)
      const second = mergeOf(repo, branches.get(`budget/${one}`)!, branches.get(`budget/${other}`)!, `budget/${other}`)
      const raised = (path: string, text: string): boolean => text === real[path]!.replace(/\d+/, (n) => String(Number(n) + 100))
      if (!merged.clean || !second.clean || !raised(one, merged.text) || !raised(other, second.text)) failed.push(`${one} + ${other}`)
    }
    expect(failed).toEqual([])
  }, 60_000)

  it('still conflict when they raise the same limit to different numbers, which is a real disagreement', () => {
    const [path] = paths as [string]
    const repoTwo = repoWithBranches({ [`budget/${path}`]: real[path]! }, [`budget/${path}`])
    try {
      git(repoTwo.repo, 'switch', '-q', '-c', 'other', 'main')
      writeFileSync(join(repoTwo.repo, `budget/${path}`), '1\n')
      git(repoTwo.repo, 'commit', '-q', '-a', '-m', 'another number')
      expect(mergeOf(repoTwo.repo, repoTwo.branches.get(`budget/${path}`)!, 'other', `budget/${path}`).clean).toBe(false)
    } finally {
      rmSync(repoTwo.repo, { recursive: true, force: true })
    }
  })
})

describe('the budget as one file, which this layout replaces', () => {
  it('conflicts for two pull requests that raise neighbouring chunks, though they disagree about nothing', () => {
    const lines = (numbers: readonly number[]): string => {
      const rows = ['Markdown', 'SettingsPage', 'BudgetTab', 'TasksTab'].map((name, at) => `    "${name}": ${numbers[at]}${at < 3 ? ',' : ''}`)
      return `{\n  "loadGzip": {\n${rows.join('\n')}\n  }\n}\n`
    }
    const { repo } = repoWithBranches({ 'budget.json': lines([54000, 28500, 26900, 19700]) }, [])
    try {
      for (const [branch, numbers] of [['a', [54000, 28600, 26900, 19700]], ['b', [54000, 28500, 27000, 19700]]] as const) {
        git(repo, 'switch', '-q', '-c', branch, 'main')
        writeFileSync(join(repo, 'budget.json'), lines(numbers))
        git(repo, 'commit', '-q', '-a', '-m', branch)
      }
      expect(mergeOf(repo, 'a', 'b', 'budget.json').clean).toBe(false)
    } finally {
      rmSync(repo, { recursive: true, force: true })
    }
  })
})
