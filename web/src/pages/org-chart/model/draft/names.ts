import { entriesOf } from './change'
import type { OrgDefinition } from '@/api/clientApi'

// The closed table in label_fold.rs. The vectors pin these mappings independently of the browser's locale.
const lookalikes = new Map([...'АВЕКМНОРСТХУІЈЅԚԜавекмнорстхуіјѕԛԝԁӏΑΒΕΖΗΙΚΜΝΟΡΤΥΧαβεικνορτυχıɡӧᴀ'].map((char, index) => [char, 'abekmhopctxyljsqwabekmhopctxyijsqwdlabezhlkmnoptyxabeikvoptuxigoa'[index]]))

export function foldName(text: string): string {
  const narrow = text.replace(/[！-～]/gu, (char) => String.fromCharCode(char.charCodeAt(0) - 0xfee0))
  return [...narrow].map((char) => lookalikes.get(char) ?? char).join('')
    .replace(/[I1]/g, 'l').replace(/0/g, 'o').replace(/[A-Z]/g, (upper) => upper.toLowerCase())
    .replace(/[\x00-\x2f\x3a-\x40\x5b-\x60\x7b-\x7f\u0300-\u036f\u00a0\u1680\u2000-\u200a\u202f\u205f\u3000\ufeff]/gu, '')
}

export function conflicts(org: OrgDefinition, id: string, value: string): boolean {
  const folded = foldName(value)
  if (!folded || ['owner', 'root', 'admin', 'security', 'support', 'system'].includes(folded)) return true
  return [...org.people, ...entriesOf(org.agents), ...entriesOf(org.seats), ...entriesOf(org.externals)]
    .some((item) => item.id !== id && (foldName(item.id) === folded || foldName(item.label) === folded))
}
