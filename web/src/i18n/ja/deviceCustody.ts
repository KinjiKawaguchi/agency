import type { Messages } from '../en'

export const deviceCustody: Messages['deviceCustody'] = {
  where: { hardware: 'ハードウェア', browser: 'ブラウザ', file: 'ファイル' },
  thisBrowserSays: 'このブラウザは、鍵を「ブラウザ」（外へコピーできない鍵）に保管していると伝えます。承認する端末には、それが表示されます。',
  claims: (where) => `この端末は、鍵を「${where}」に保管していると言っています。Agency にはこれを確かめられません。`,
  claimsNothing: 'この端末は、鍵の保管場所を知らせていません。ファイルの鍵として扱います。',
  claimsUnknown: 'この端末は、この画面が知らない鍵の保管場所を知らせました。この画面では承認できません。',
  via: {
    access: (email) => `Access にサインインした ${email} として、ノードに届きました。`,
    oidc: (subject) => `ID プロバイダーの ${subject} として、ノードに届きました。`,
    local: 'ノードのあるマシンから、サインインなしで直接届きました。そこで動くプログラムなら送れます。',
    notRecorded: 'どう届いたかは記録されていません。',
  },
  codeIsTheCheck: '確かめられるのはコードだけです。目の前にあり、画面にこのコードが出ている端末だけを承認してください。',
  holdsHere: (mine, theirs) => `ここで承認すると、組織のルートキーのノードが署名するまで待ちます。この端末の鍵は「${mine}」として扱われ、「${theirs}」より下の順位です。`,
  keptIn: (where) => `鍵の保管場所: 「${where}」`,
  keptInUnstated: (where) => `鍵の保管場所: 「${where}」として扱う`,
}
