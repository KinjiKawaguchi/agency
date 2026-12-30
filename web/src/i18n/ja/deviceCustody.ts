import type { Messages } from '../en'

export const deviceCustody: Messages['deviceCustody'] = {
  where: { hardware: 'ハードウェア', browser: 'ブラウザ', file: 'ファイル' },
  thisBrowserSays: 'このブラウザは、鍵を「ブラウザ」（外へコピーできない鍵）に保管していると伝えます。承認するブラウザやアプリには、それが表示されます。',
  claims: (where) => `登録を求めているブラウザやアプリは、鍵を「${where}」に保管していると言っています。Agency にはこれを確かめられません。`,
  claimsNothing: '登録を求めているブラウザやアプリは、鍵の保管場所を知らせていません。ファイルの鍵として扱います。',
  claimsUnknown: '登録を求めているブラウザやアプリは、この画面が知らない鍵の保管場所を知らせました。この画面では承認できません。',
  via: {
    access: (email) => (email === undefined ? 'このリクエストは、Access のサインインで届きました。' : `このリクエストは、Access のサインイン（${email}）で届きました。`),
    oidc: (subject) => (subject === undefined ? 'このリクエストは、OIDC のサインインで届きました。' : `このリクエストは、OIDC のサインイン（${subject}）で届きました。`),
    local: 'このリクエストは、ノードのあるマシンから、サインインなしで直接届きました。',
    notRecorded: 'このリクエストがどう届いたかは、記録されていません。',
    unknown: 'このリクエストがどう届いたかは、この画面が知らない形です。',
  },
  codeIsTheCheck: '確かめられるのはコードだけです。目の前にあり、画面にこのコードが出ているブラウザやアプリだけを承認してください。',
  holdsHere: (mine, theirs) => `このブラウザの鍵は「${mine}」として扱われ、登録を求めている鍵の「${theirs}」より弱い扱いです。そのため、組織の鍵を持つノードが署名するまで登録を待ちます。`,
}
