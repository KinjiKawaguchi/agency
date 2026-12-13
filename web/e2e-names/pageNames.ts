import { chromium, type BrowserContext } from '@playwright/test'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

// The lookups of names that a request's page causes (docs/protocol.md, "Request pages"): a name is looked up before any request is made, by a request or by a hint (`dns-prefetch`, `preconnect`), so no
// server that counts requests can see it. The browser writes every lookup it makes to its net log, and the log is read when the browser is closed. The browser is a whole Chromium in a profile of its own, not a
// private window and not the headless shell: hints are the work of the browser's loading predictor, which the shell does not have and a private window does not run, so a run in either would count 0 for a page
// that the browser in use would let look names up.

/** The name an attempt looks up in one place (`app` or `control`): its own, so that what one attempt does is not counted for another. */
export const nameOf = (where: 'app' | 'control', id: string): string => `${where}-${id}.probe.example`

export interface NameWatch {
  context: BrowserContext
  /** Closes the browser and says how many times each name was looked up (a lookup is a request to the browser's resolver, whether or not a request follows). */
  finish: () => Promise<Map<string, number>>
}

interface NetLog {
  constants: { logEventTypes: Record<string, number>; logEventPhase: Record<string, number> }
  events: Array<{ type: number; phase: number; params?: { host?: string } }>
}

/**
 * The lookups in a net log, by host name. A lookup is a resolver request that began or a resolver job that began, whichever the log shows more of: a request that finds a job already running (or an answer kept)
 * has no job of its own, and a job may begin for a request the log does not show. A name is counted once for each.
 */
export function lookupsIn(log: NetLog): Map<string, number> {
  const types = log.constants.logEventTypes
  const begin = log.constants.logEventPhase['PHASE_BEGIN']
  const requests = new Map<string, number>()
  const jobs = new Map<string, number>()
  for (const event of log.events) {
    if (event.phase !== begin) continue
    const counted = event.type === types['HOST_RESOLVER_MANAGER_REQUEST'] ? requests : event.type === types['HOST_RESOLVER_MANAGER_JOB'] ? jobs : undefined
    const host = hostNameOf(event.params?.host ?? '')
    if (counted !== undefined && host !== '') counted.set(host, (counted.get(host) ?? 0) + 1)
  }
  const seen = new Map<string, number>()
  for (const host of new Set([...requests.keys(), ...jobs.keys()])) seen.set(host, Math.max(requests.get(host) ?? 0, jobs.get(host) ?? 0))
  return seen
}

/** The name in the host a resolver request shows (`https://name`, `name:443` or `name`). */
export function hostNameOf(host: string): string {
  return host.replace(/^[a-z]+:\/\//, '').replace(/[:/].*$/, '')
}

/** A whole Chromium in a profile of its own, with every lookup it makes written to a log. */
export async function watchNames(baseURL: string): Promise<NameWatch> {
  const directory = mkdtempSync(join(tmpdir(), 'agency-names-'))
  const log = join(directory, 'net.json')
  const executablePath = process.env.AGENCY_CHROMIUM_PATH
  const context = await chromium.launchPersistentContext(join(directory, 'profile'), {
    baseURL,
    // The browser's own wish to look names up ahead of time is what is measured, so its background networking is left as it is.
    ignoreDefaultArgs: ['--disable-background-networking'],
    args: ['--site-per-process', `--log-net-log=${log}`, '--net-log-capture-mode=Everything'],
    ...(executablePath === undefined ? { channel: 'chromium' } : { executablePath }),
  })
  return {
    context,
    finish: async () => {
      await context.close()
      const seen = lookupsIn(JSON.parse(readFileSync(log, 'utf8')) as NetLog)
      rmSync(directory, { recursive: true, force: true })
      return seen
    },
  }
}
