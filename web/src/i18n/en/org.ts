// The org chart screen.

export const org = {
  chartLabel: 'Organization chart',
  allChartLabel: 'Chart of every organization',
  allOrgs: 'All organizations',
  allTitle: 'All your organizations',
  orgUnavailable: 'Could not be read',
  someUnread: 'Some teams could not be read',
  title: (label: string) => `${label} organization`,
  whole: 'Back to the whole organization',
  chooseOrg: 'Organization',
  kinds: { account: 'Account', organization: 'Organization', department: 'Department', team: 'Team', member: 'Member', lead: 'Lead (agent)', agent: 'Agent' },
  ledBy: (name: string) => `Led by ${name}`,
  noHead: 'No head',
  you: 'You',
  answerer: 'Answers only',
  agents: (total: number, working: number) => `${total} agents, ${working} working`,
  oldData: 'Old data',
  yourTurn: 'Waiting for your answer',
  emptyDepartment: 'Nobody is in this department yet.',
  teamUnavailable: 'Could not read this team',
  view: {
    toolbar: 'Chart view',
    zoom: 'Zoom',
    fit: 'Fit to width',
    zoomIn: 'Zoom in',
    zoomOut: 'Zoom out',
    actualSize: 'Actual size',
    download: 'Download as image',
    pngHint: 'A picture to put in a document or a slide',
    svgHint: 'Opens in a browser; a drawing or presentation program may show it empty',
    downloadFailed: (format: string, reason: string) => `Could not make the ${format.toUpperCase()}: ${reason}${format === 'png' ? ' Try the SVG, and open it in a browser.' : ''}`,
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    org: typeof org
  }
}
