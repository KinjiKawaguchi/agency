// Real nodes for end-to-end runs: a throwaway data directory and a port for each, the node's own commands to set an org up, `agency serve`, and
// a stand-in for the harness's runtime (`fake-scrum.mjs`). Nothing here is the mock node: what a test does goes through the built node, the
// web client it embeds, and the browser. The binary is `AGENCY_BIN` (the built `agency`, with `web/dist` embedded: build the web client first).
import { spawn, spawnSync, type ChildProcess } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, existsSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, type Locator, type Page } from '@playwright/test'

const here = dirname(fileURLToPath(import.meta.url))

/** The node's binary: `AGENCY_BIN`, else the debug build of this checkout. */
export const agencyBinary = (): string => {
  const path = resolve(process.env.AGENCY_BIN ?? join(here, '../../target/debug/agency'))
  if (!existsSync(path)) throw new Error(`the node's binary is not at ${path}: build it (cargo build -p agency-node, after npm run build) or set AGENCY_BIN`)
  return path
}

/** The port a node of this run listens on: `AGENCY_E2E_NODE_PORT` when the machine gives each person a range, else one nothing listens on now. */
export async function nodePort(): Promise<number> {
  const given = Number(process.env.AGENCY_E2E_NODE_PORT)
  return Number.isInteger(given) && given > 0 ? given : freePort()
}

/** A port nothing listens on now. */
export function freePort(): Promise<number> {
  return new Promise((done, fail) => {
    const probe = createServer()
    probe.once('error', fail)
    probe.listen(0, '127.0.0.1', () => {
      const address = probe.address()
      probe.close(() => (typeof address === 'object' && address !== null ? done(address.port) : fail(new Error('no port'))))
    })
  })
}

export interface NodeSpec {
  /** The node's account id and the label people see. */
  account: string
  label: string
  /** The passphrase the org's root key is kept under, for a run whose node adds a browser's key; a plain file without one. */
  rootPassphrase?: string
}

export class TestNode {
  readonly dir: string
  readonly stateDir: string
  /**
   * The environment of every command this node runs: its own home and configuration directory inside the run's temp root, so that the root keys
   * `agency org-create` writes (`$XDG_CONFIG_HOME/agency/root-keys`) and anything the node reads from a home stay there and go with `stop`.
   */
  readonly env: NodeJS.ProcessEnv
  readonly url: string
  /** The passphrase the org's root key is kept under (`createOrgUnderPassphrase`); none for a key in a plain file, the default. */
  private rootPassphrase: string | undefined
  private serving: ChildProcess | undefined
  private output = ''

  private constructor(
    readonly spec: NodeSpec,
    readonly port: number,
    private readonly root: string,
  ) {
    this.dir = join(root, 'node')
    this.stateDir = join(root, 'runtime')
    this.env = { ...process.env, HOME: join(root, 'home'), XDG_CONFIG_HOME: join(root, 'config') }
    this.url = `http://127.0.0.1:${port}`
  }

  /** Makes a node: its account and configuration (`agency init`), with the stand-in runtime as its harness. Not serving yet. */
  static create(spec: NodeSpec, port: number): TestNode {
    const root = mkdtempSync(join(tmpdir(), `agency-e2e-${spec.account}-`))
    const node = new TestNode(spec, port, root)
    for (const made of [node.stateDir, node.env.HOME, node.env.XDG_CONFIG_HOME]) mkdirSync(String(made), { recursive: true })
    node.agency('init', '--account', spec.account, '--label', spec.label, '--url', node.url, '--listen', `127.0.0.1:${port}`, '--scrum', join(here, 'fake-scrum.mjs'))
    node.allowLocalOrigins()
    return node
  }

  /** Lets the node write, take and connect to a team's node at a loopback address, where these nodes run (`federation.allowLocalOrigins`). */
  private allowLocalOrigins(): void {
    const path = join(this.dir, 'config.json')
    const config = JSON.parse(readFileSync(path, 'utf8')) as { federation?: object }
    writeFileSync(path, JSON.stringify({ ...config, federation: { ...config.federation, allowLocalOrigins: true } }, null, 2))
  }

  /** Runs one of the node's commands on this node's data directory and gives what it printed. A command that fails throws, with its output. */
  agency(command: string, ...args: string[]): string {
    const done = spawnSync(agencyBinary(), [command, '--dir', this.dir, ...args], { encoding: 'utf8', env: this.env })
    const text = `${done.stdout}${done.stderr}`
    if (done.status !== 0) throw new Error(`agency ${command} failed (${done.status}): ${text}`)
    return text
  }

  /** Creates an org this node holds the root key of, with a team that runs here under the stand-in runtime. */
  createOrg(org: string, label: string, team: string, teamLabel: string): void {
    this.agency('org-create', '--org', org, '--label', label)
    this.agency('team-add', '--org', org, '--team', team, '--label', teamLabel, '--state-dir', this.stateDir)
  }

  /**
   * Creates an org whose root key is kept under `passphrase` (`agency org-create --passphrase`), with a team that runs here under the stand-in runtime.
   * The node asks for the passphrase at each signing, which is the presence a change that adds a browser's key waits for (docs/protocol.md, "Key
   * custody"): `signHeld` types it, as the owner does at the node's terminal. Both commands sign a version, so both run at a terminal.
   */
  async createOrgUnderPassphrase(org: string, label: string, team: string, teamLabel: string, passphrase: string): Promise<void> {
    this.rootPassphrase = passphrase
    await this.atTerminal(['org-create', '--org', org, '--label', label, '--passphrase'], passphrase)
    await this.atTerminal(['team-add', '--org', org, '--team', team, '--label', teamLabel, '--state-dir', this.stateDir], passphrase)
  }

  /** The files of the stand-in runtime: what a test arranges for it, and what it recorded. */
  arrange(name: string, value: unknown): void {
    writeFileSync(join(this.stateDir, name), JSON.stringify(value))
  }

  recorded(name: string): unknown[] {
    const path = join(this.stateDir, name)
    return existsSync(path)
      ? readFileSync(path, 'utf8')
          .split('\n')
          .filter((line) => line !== '')
          .map((line) => JSON.parse(line) as unknown)
      : []
  }

  /**
   * Starts `agency serve` and waits until the Client API answers, for `answerWithinMs` at most. A node that stops at start or does not answer is
   * stopped and its directories removed before this throws: no test receives it, so nothing else would stop it.
   */
  async serve(answerWithinMs = 20_000): Promise<void> {
    // Through the guard, which stops the node when this process is gone, however it ended; its own process group, so that one kill reaches both.
    const child = spawn(process.execPath, [join(here, 'serve-guard.mjs'), String(process.pid), this.root, agencyBinary(), 'serve', '--dir', this.dir], {
      stdio: ['ignore', 'pipe', 'pipe'],
      env: this.env,
      detached: true,
    })
    child.stdout.on('data', (chunk) => (this.output += String(chunk)))
    child.stderr.on('data', (chunk) => (this.output += String(chunk)))
    this.serving = child
    const stopAt = Date.now() + answerWithinMs
    for (;;) {
      if (child.exitCode !== null) throw new Error(`the node ${this.spec.account} stopped at start: ${await this.stop()}`)
      try {
        // Each try waits a moment only: something on the port that never answers holds no try longer.
        if ((await fetch(`${this.url}/api/me`, { signal: AbortSignal.timeout(1_000) })).ok) return
      } catch {
        // Not listening yet, or not answering.
      }
      if (Date.now() > stopAt) throw new Error(`the node ${this.spec.account} did not answer in ${answerWithinMs} ms: ${await this.stop()}`)
      await new Promise((wait) => setTimeout(wait, 100))
    }
  }

  /**
   * Stops the node and removes its directories; what it printed is kept for a failure to show. A node that does not stop within a few seconds of
   * the interrupt is killed. (A test process that never gets here leaves the stopping to the guard `serve` starts the node through.)
   */
  async stop(): Promise<string> {
    const child = this.serving
    if (child !== undefined && child.exitCode === null && child.signalCode === null) {
      const exited = new Promise((done) => child.once('exit', done))
      child.kill('SIGINT')
      // The guard passes the interrupt on and kills the node itself after its own few seconds; this is for a guard that does not answer, and takes the node with it.
      const killer = setTimeout(() => killGroup(child), STOP_WITHIN_MS)
      await exited
      clearTimeout(killer)
    }
    rmSync(this.root, { recursive: true, force: true })
    return this.output
  }

  /**
   * Approves the device that asked to be added, as the person does at the node's terminal: `agency device-add` takes a `y` only when it is typed at
   * a terminal, so it runs under `script`, which gives it a pseudo-terminal (Linux, util-linux).
   *
   * The browser asks over the network and the page shows its pairing code from its own key, so the node can still be without the request when this is called: the command
   * then refuses with "no device is waiting to be added" and changes nothing. That refusal, and only that, is asked again every half second until the node holds the request,
   * within `DEVICE_WAITS_WITHIN_MS`; any other failure, or the same refusal after that, is the test's failure.
   */
  async approveDevice(): Promise<string> {
    const giveUpAt = Date.now() + DEVICE_WAITS_WITHIN_MS
    for (;;) {
      try {
        return await this.atTerminal(['device-add'])
      } catch (error) {
        const isNoRequestYet = error instanceof Error && error.message.includes(NO_DEVICE_WAITING)
        if (!isNoRequestYet || Date.now() >= giveUpAt) throw error
        await new Promise((resolve) => setTimeout(resolve, 500))
      }
    }
  }

  /**
   * Signs what waits for the root key, as the person does with `agency root-sign`, answering `y` to each prompt and `passphrase` (the org's, by
   * default) to each passphrase it asks. A device that states `browser` or `hardware` and that the account key added waits for it (docs/protocol.md,
   * "Devices"): `approveDevice` and then this add it, on a node whose root key is under a passphrase. A node whose root key is in a plain file leaves
   * it waiting, and says so. A wrong passphrase is asked again until the node gives up and leaves the change waiting: `root-sign` still ends with 0, so
   * what it printed and `agency status` say whether it signed.
   */
  signHeld(org = 'acme', passphrase = this.rootPassphrase): Promise<string> {
    return this.atTerminal(['root-sign', '--org', org], passphrase)
  }

  /** Runs one of the node's commands under a pseudo-terminal, typing `y` at each `[y/N]` it asks, and `passphrase` at each passphrase it asks. */
  private atTerminal([command, ...args]: readonly string[], passphrase?: string): Promise<string> {
    return atTerminal([agencyBinary(), command, '--dir', this.dir, ...args].join(' '), this.env, TERMINAL_WITHIN_MS, passphrase)
  }

  /**
   * Lets the team's agents take messages from devices of these custodies: the team's `talk` in the org's definition, the one setting the node reads
   * (docs/talk.md). The hardware alone is the default and changes nothing. For more, the org moves to units first (`agency org-shape`), where the
   * setting has its place, and `agency talk-custody` asks for it. A change that lets browsers write is signed only with the root key's presence,
   * so it is signed here with the passphrase, as `signHeld` does: a node whose root key is in a plain file cannot let browsers write, and this
   * throws. Before `serve`.
   */
  async setTalkCustody(org: string, team: string, custody: readonly string[]): Promise<void> {
    // The hardware alone is what a team takes when the definition sets nothing: nothing to sign.
    if (custody.every((one) => one === 'hardware')) return
    if (this.rootPassphrase === undefined) throw new Error('only a root key kept under a passphrase lets browsers write: give the node a rootPassphrase')
    await this.atTerminal(['org-shape', '--org', org, '--plain', '--yes'], this.rootPassphrase)
    const asked = this.agency('talk-custody', '--org', org, '--team', team, '--custody', custody.join(','))
    if (!asked.includes('agency root-sign')) return
    await this.signHeld(org)
    if (this.agency('status').includes('wait for the root key')) throw new Error(`the talk setting of ${org}/${team} was not signed`)
  }
}

/** Kills the process and what it started, which are in one group (a process started `detached`). */
function killGroup(child: ChildProcess): void {
  try {
    if (child.pid === undefined) child.kill('SIGKILL')
    else process.kill(-child.pid, 'SIGKILL')
  } catch {
    // It has gone already.
  }
}

/** How long a node has to stop after the interrupt before it is killed. */
const STOP_WITHIN_MS = 5_000

/** How long a command at the terminal has to finish: one that asks nothing it expects, or hangs, fails the test instead of the whole run. */
export const TERMINAL_WITHIN_MS = 30_000
/** What `agency device-add` says when the node holds no request of a device (crates/agency-node/src/device_cli.rs). */
const NO_DEVICE_WAITING = 'no device is waiting to be added'
/** How long `approveDevice` waits for the node to hold the request of the browser that asked. */
const DEVICE_WAITS_WITHIN_MS = 20_000

/** Where the node asks for a root key's passphrase: twice for a new key, and once to open one (again after a wrong one, until it gives up). */
const PASSPHRASE_PROMPT = /(?:New passphrase|Passphrase) for the root key of [^\s:]+: |Again: /g

/**
 * Runs `line` under `script`, which gives it a pseudo-terminal (Linux, util-linux), typing `y` at each `[y/N]` it asks, and `passphrase`, when it is
 * given, at each passphrase it asks. A command that has not finished within `withinMs` is killed, and the call fails with what it printed.
 *
 * A passphrase typed before the command turns the terminal's echo off is echoed, so it is taken out of everything this returns or throws. Even so,
 * a caller that gives a passphrase never prints or logs what this returns, in a message of its own or by an assertion that shows the text when it
 * fails: it asks whether the text says what it expects (`includes`), and names that in the assertion.
 */
export async function atTerminal(line: string, env: NodeJS.ProcessEnv, withinMs = TERMINAL_WITHIN_MS, passphrase?: string): Promise<string> {
  const run = spawn('script', ['-qec', line, '/dev/null'], { stdio: ['pipe', 'pipe', 'pipe'], env, detached: true })
  let text = ''
  let answered = 0
  let typedPassphrase = 0
  run.stdout.on('data', (chunk) => {
    text += String(chunk)
    const asked = text.match(/\[y\/N\] /g)?.length ?? 0
    for (; answered < asked; answered += 1) run.stdin.write('y\n')
    const askedPassphrase = passphrase === undefined ? 0 : (text.match(PASSPHRASE_PROMPT)?.length ?? 0)
    for (; typedPassphrase < askedPassphrase; typedPassphrase += 1) run.stdin.write(`${passphrase}\n`)
  })
  run.stderr.on('data', (chunk) => (text += String(chunk)))
  let isTimedOut = false
  // The whole group: `script` and the command it runs under the pseudo-terminal.
  const timer = setTimeout(() => {
    isTimedOut = true
    if (run.pid !== undefined) process.kill(-run.pid, 'SIGKILL')
  }, withinMs)
  const status = await new Promise<number | null>((done) => run.once('exit', done))
  clearTimeout(timer)
  const told = passphrase === undefined ? text : text.replaceAll(passphrase, '(the passphrase)')
  if (isTimedOut) throw new Error(`\`${line}\` did not finish in ${withinMs} ms: ${told}`)
  if (status !== 0) throw new Error(`\`${line}\` failed (${status}): ${told}`)
  return told
}

/** Runs `steps` on a node just made, and stops it (removing its directories) when a step throws: no test receives it, so nothing else would. */
async function setUp(node: TestNode, steps: () => Promise<void>): Promise<TestNode> {
  try {
    await steps()
    return node
  } catch (error) {
    await node.stop()
    throw error
  }
}

/**
 * Has the browser ask the node to add it, and gives the pairing code the page shows. The code is drawn from the browser's own key, so it is on the page before the node has
 * the request: `agency device-add` run on seeing it can find no device waiting. The page says it waits for approval only once the node's list holds the request, so the
 * code is read after that.
 */
export async function askToBeAdded(page: Page): Promise<string> {
  await page.getByRole('button', { name: 'Request registration' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  return (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
}

/** The line of this browser in the page's list of the added devices: there is one once the node has added it, and none before. */
export const thisDeviceAdded = (page: Page): Locator =>
  page
    .getByRole('region', { name: 'Added devices' })
    .getByRole('listitem')
    .filter({ has: page.getByText('this device', { exact: true }) })

/** The page shows this browser among the added devices, under the name it asked with, and no longer asks to add it or waits for an approval. */
export async function expectThisDeviceAdded(page: Page): Promise<void> {
  await expect(thisDeviceAdded(page)).toHaveCount(1)
  await expect(thisDeviceAdded(page)).toContainText('Browser')
  await expect(page.getByText('This device is not added yet')).toHaveCount(0)
  await expect(page.getByText('Waiting for you to approve this device')).toHaveCount(0)
}

/** The page says, behind the mark beside this browser's state, that its key is kept in the browser. */
export async function expectCustodyStated(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'About this device’s key', exact: true }).click()
  await expect(page.getByText(/This browser says its key is kept in “browser”/)).toBeVisible()
  await page.keyboard.press('Escape')
}

/**
 * Makes the browser ask to be added as it did before it stated where its key is kept: the request leaves out `custody`, so the device counts as a
 * `file` key. A browser that states `browser` is added only with the root key's presence (docs/protocol.md, "Key custody"), which a node whose
 * root key is in a plain file, the default here, does not give: `agency root-sign` there says so (a node made with `rootPassphrase` gives it). A run that needs a device able to decide, and not the
 * hold, asks this way before it clicks "Add this device".
 */
export async function askWithoutStatingCustody(page: Page): Promise<void> {
  await page.route('**/api/devices/requests', async (route) => {
    const request = route.request()
    if (request.method() !== 'POST') return route.continue()
    const stated = Object.entries(request.postDataJSON() as Record<string, unknown>).filter(([name]) => name !== 'custody')
    return route.continue({ postData: JSON.stringify(Object.fromEntries(stated)) })
  })
}

/** An agent of the team that takes messages: a participant of the view with its `talkWith`, and how it answers. */
export interface TalkingAgent {
  talkWith: string
  label: string
  /** What the agent answers to each message, and how many seconds after it was handed over. */
  reply: { text: string; afterSeconds?: number }
  /** The custodies of the keys the team takes messages from (the team's `talk` in the org's definition): a phone's alone unless a run says otherwise. A browser's needs a `rootPassphrase`. */
  custody?: readonly string[]
}

/**
 * A running node with a team. What the stand-in runtime holds (`arranged`, a file name and its content each) is written before the node serves: a node
 * keeps the view it read for up to a minute, so a file written later would not show at once.
 */
export async function startNode(spec: NodeSpec, arranged: Record<string, unknown> = {}, org = 'acme', team = 'app', port?: number): Promise<TestNode> {
  const node = TestNode.create(spec, port ?? (await freePort()))
  return setUp(node, async () => {
    node.createOrg(org, 'Acme', team, 'App')
    for (const [name, value] of Object.entries(arranged)) node.arrange(name, value)
    await node.serve()
  })
}

/**
 * A running node whose team has an agent that takes messages and answers them, from the devices `agent.custody` names (a phone's alone unless it
 * says otherwise; set in the org's definition, see `setTalkCustody`). `port` is the run's own, when it has one; else a free one.
 */
export async function startTalkingNode(spec: NodeSpec, agent: TalkingAgent, port?: number, org = 'acme', team = 'app'): Promise<TestNode> {
  const node = TestNode.create(spec, port ?? (await nodePort()))
  return setUp(node, async () => {
    if (spec.rootPassphrase === undefined) node.createOrg(org, 'Acme', team, 'App')
    else await node.createOrgUnderPassphrase(org, 'Acme', team, 'App', spec.rootPassphrase)
    if (agent.custody !== undefined) await node.setTalkCustody(org, team, agent.custody)
    const participant = { id: agent.talkWith, label: agent.label, kind: 'agent', role: 'lead', state: 'idle', status: 'Waiting for work', holding: [], talkWith: agent.talkWith }
    node.arrange('people.json', [participant])
    node.arrange('reply.json', agent.reply)
    await node.serve()
  })
}
