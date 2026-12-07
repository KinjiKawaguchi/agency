// A maintenance plugin's panels, for the dev mock and for captures: fictional repositories and numbers, in the shape the protocol gives (a text part, a table part, the state of each rule).
// It is attached to the unit `dev`, so `dev` shows it as its own and the units under it as a reference.
const REPOSITORIES: ReadonlyArray<readonly [string, string, string, string]> = [
  ['acme-py', 'Dependabot alerts are off', '5 open, the oldest 198 days', 'Dec 2'],
  ['acme-js', 'Dependabot alerts are off', 'none', 'Apr 18'],
  ['widget-core', '2 critical, 14 high, 16 medium, 5 low', '4 open, the oldest 38 days', 'Nov 2'],
  ['lab-notes', 'none', '2 open, the oldest 16 days', 'Nov 26'],
]

export const MAINTENANCE_PANELS: readonly unknown[] = [
  {
    plugin: 'maintenance',
    label: 'Maintenance state',
    reads: 'Dependabot alerts and dependency-update pull requests, from GitHub',
    unit: 'dev',
    everySeconds: 3600,
    state: 'ok',
    readAt: '2026-11-24T11:30:00Z',
    parts: [
      { type: 'text', text: '4 repositories, 3 of them break a rule.', tone: 'warn' },
      { type: 'table', columns: ['Repository', 'Vulnerability alerts', 'Dependency updates', 'Last update'], rows: REPOSITORIES.map((row) => [...row]),
        tones: [
          { row: 0, column: 1, tone: 'warn' },
          { row: 0, column: 2, tone: 'warn' },
          { row: 1, column: 1, tone: 'warn' },
          { row: 1, column: 2, tone: 'good' },
          { row: 2, column: 1, tone: 'warn' },
          { row: 2, column: 2, tone: 'warn' },
          { row: 3, column: 1, tone: 'good' },
          { row: 3, column: 2, tone: 'warn' },
        ],
      },
    ],
    rules: [
      { rule: 'alerts', label: 'No critical or high vulnerability alerts', kind: 'atMost', unit: 'count', state: 'broken', measure: '1', limit: '0', beyond: { count: 1, items: ['widget-core'] } },
      { rule: 'age', label: 'No dependency update waiting for 7 days or more', kind: 'atMost', unit: 'seconds', state: 'broken', measure: '17107200', limit: '604800', beyond: { count: 3, items: ['acme-py', 'widget-core', 'lab-notes'] } },
    ],
  },
]

export const MAINTENANCE_ATTACHMENTS: readonly unknown[] = [{ unit: 'dev', plugin: 'maintenance', state: 'ok', broken: 2, unknown: 0, marked: true }]

export const MAINTENANCE_PLUGIN: unknown = {
  id: 'maintenance',
  label: 'Maintenance state',
  reads: 'Dependabot alerts and dependency-update pull requests, from GitHub',
  provider: 'command',
  isOn: true,
  version: '1',
  keys: [{ name: 'Repository token', isSet: true }],
  settings: [],
  rules: [
    { id: 'alerts', label: 'No critical or high vulnerability alerts', kind: 'atMost', measure: 'alerts', unit: 'count', default: '0' },
    { id: 'age', label: 'No dependency update waiting for 7 days or more', kind: 'atMost', measure: 'age', unit: 'seconds', default: '604800' },
  ],
  attachedTo: [{ org: 'acme', unit: 'dev' }],
}
