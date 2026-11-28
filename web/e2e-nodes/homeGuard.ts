// A run against real nodes writes nothing to the configuration of the person who runs it: each node has its own home and configuration directory in
// its temp root (`TestNode.env`). This setup takes a picture of `agency`'s directory there (`$XDG_CONFIG_HOME/agency`, else `~/.config/agency`) before the
// run, and the teardown it returns fails the run when anything in it was added, changed or removed, such as a root key an `agency org-create` left.
import { existsSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

/** The directory of `agency`'s own configuration for the person running the tests. */
export const runnersAgencyConfig = (): string => join(process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), 'agency')

/** Every file under `dir`, with its size and the time it was last written, by its path in `dir`. */
export function picture(dir: string): Map<string, string> {
  const found = new Map<string, string>()
  const walk = (at: string, prefix: string): void => {
    for (const entry of readdirSync(at, { withFileTypes: true })) {
      const path = join(at, entry.name)
      const name = join(prefix, entry.name)
      if (entry.isDirectory()) walk(path, name)
      else {
        const stats = statSync(path)
        found.set(name, `${stats.size} ${stats.mtimeMs}`)
      }
    }
  }
  if (existsSync(dir)) walk(dir, '')
  return found
}

/** What differs between two pictures: each path added, changed or removed. */
export function changes(before: Map<string, string>, after: Map<string, string>): string[] {
  const added = [...after.keys()].filter((name) => !before.has(name)).map((name) => `added ${name}`)
  const removed = [...before.keys()].filter((name) => !after.has(name)).map((name) => `removed ${name}`)
  const changed = [...after.keys()].filter((name) => before.has(name) && before.get(name) !== after.get(name)).map((name) => `changed ${name}`)
  return [...added, ...changed, ...removed]
}

export default function homeGuard(): () => void {
  const dir = runnersAgencyConfig()
  const before = picture(dir)
  return () => {
    const found = changes(before, picture(dir))
    if (found.length > 0) throw new Error(`the run wrote to ${dir}, which belongs to the person running it: ${found.join(', ')}`)
  }
}
