import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// The screens that are built of the common parts (shared/ui) alone: a control, a text size and a colour of their own have no place in them. A folder is added when its screen has moved.
const FOLDERS = ['pages/settings', 'pages/org-pages', 'widgets/page-rows']
// These still have a control or a text size of their own. One that is built of the parts leaves the list, and none is added.
const NOT_BUILT_YET = [
  'pages/org-pages/ui/approvals/WaitingClaims.tsx',
  'pages/org-pages/ui/history/history.css',
  'pages/org-pages/ui/members/ClaimLinkSheet.tsx',
  'pages/org-pages/ui/members/MembersSection.tsx',
  'pages/org-pages/ui/members/OrgMembersView.tsx',
  'pages/org-pages/ui/members/members.css',
]
// The drawn pictures show a screen made small, so some of their words are smaller than any on a page. No other size is added.
const IN_PICTURES = [
  'pages/settings/ui/look/confirmPicture.css: 10px',
  'pages/settings/ui/look/confirmPicture.css: 11px',
  'pages/settings/ui/signers/approvingPicture.css: 10px',
  'pages/settings/ui/signers/approvingPicture.css: 11px',
  'pages/settings/ui/signers/approvingPicture.css: 12.5px',
  'pages/settings/ui/signers/approvingPicture.css: 15px',
]

const CONTROL = /<(?:button|input|select|textarea)\b/g
const TEXT_SIZE = /\bfont(?:-size)?:[^;}]*?([\d.]+(?:px|r?em|pt))/g
// A size written where the part is drawn: a class in brackets, or a style.
const TEXT_SIZE_DRAWN = /\btext-\[[\d.]+[a-z]+\]|\bfontSize\b/g
const COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab)\(/gi

const files = (end: RegExp) =>
  FOLDERS.flatMap((folder) =>
    readdirSync(join(process.cwd(), 'src', folder), { recursive: true, encoding: 'utf8' })
      .filter((file) => end.test(file) && !file.includes('.test.') && !NOT_BUILT_YET.includes(`${folder}/${file}`))
      .map((file) => ({ file: `${folder}/${file}`, text: readFileSync(join(process.cwd(), 'src', folder, file), 'utf8') })),
  )
const found = (end: RegExp, what: RegExp): string[] => files(end).flatMap(({ file, text }) => [...text.matchAll(what)].map((one) => `${file}: ${one[1] ?? one[0]}`))

describe('the screens built of the common parts', () => {
  it('have no control of their own', () => {
    expect(files(/\.tsx$/).length).toBeGreaterThan(0)
    expect(found(/\.tsx$/, CONTROL)).toEqual([])
  })

  it('have no text size of their own, but in the drawn pictures', () => {
    expect([...new Set(found(/\.css$/, TEXT_SIZE))].sort()).toEqual(IN_PICTURES)
  })

  it('have no text size where a part is drawn', () => {
    expect(found(/\.tsx$/, TEXT_SIZE_DRAWN)).toEqual([])
    expect('text-[15px] text-sm fontSize: 15'.match(TEXT_SIZE_DRAWN)).toEqual(['text-[15px]', 'fontSize'])
  })

  it('have no colour of their own', () => {
    expect(found(/\.css$/, COLOUR)).toEqual([])
  })
})
