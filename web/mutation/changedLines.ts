// The lines a pull request adds or changes in the client's own sources: what mutation testing looks at. Pure: the diff comes in as text.

/** A run of changed lines of one file, both ends included, numbered from 1. */
export interface Range {
  readonly file: string
  readonly from: number
  readonly to: number
}

/** Tests, their helpers, type declarations and the words of the screens are not deciding code: a mutant there says nothing a test could pin. */
const NOT_MUTATED = [/\.test\.tsx?$/, /\.d\.ts$/, /^src\/test\//, /^src\/i18n\//]

export function isMutated(file: string): boolean {
  return /^src\/.*\.tsx?$/.test(file) && !NOT_MUTATED.some((pattern) => pattern.test(file))
}

const HEADER = /^\+\+\+ b\/(.+)/
const HUNK = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@/

/** The added lines of a `git diff -U0 --relative` of the client's folder, by file: a hunk that only deletes adds none. */
export function addedRanges(diff: string): Range[] {
  const ranges: Range[] = []
  let file: string | undefined // the file whose hunks come next, when it is one to mutate
  for (const line of diff.split('\n')) {
    if (line.startsWith('+++ ')) {
      // Stryker disable next-line StringLiteral: any text that is no source file does the same as an empty one
      const path = HEADER.exec(line)?.[1] ?? ''
      file = isMutated(path) ? path : undefined
      continue
    }
    const hunk = HUNK.exec(line)
    if (file === undefined || hunk === null) continue
    const from = Number(hunk[1])
    const count = hunk[2] === undefined ? 1 : Number(hunk[2])
    if (count > 0) ranges.push({ file, from, to: from + count - 1 })
  }
  return ranges
}

export interface Selection {
  /** The ranges as Stryker's `--mutate` names them: `file:from-to`. */
  readonly mutate: string[]
  readonly lines: number
  /** Changed lines left out because the run takes at most `mostLines`. */
  readonly leftOut: number
}

/** The first `mostLines` changed lines, whole ranges where they fit and the last one cut short; the rest is counted, never dropped without a word. */
export function select(ranges: readonly Range[], mostLines: number): Selection {
  const mutate: string[] = []
  let lines = 0
  let leftOut = 0
  for (const range of ranges) {
    const room = mostLines - lines
    const size = range.to - range.from + 1
    if (room <= 0) {
      leftOut += size
      continue
    }
    const taken = Math.min(size, room)
    mutate.push(`${range.file}:${range.from}-${range.from + taken - 1}`)
    lines += taken
    leftOut += size - taken
  }
  return { mutate, lines, leftOut }
}
