// The words of the app's history screen that the web does not say: the app lists the versions of the org, and the web its changes.
export const ownWords = {
  en: {
    'about.history': 'Every version of the org the node keeps, newest first: when the root signed it, what its signature showed, and what it changed. It is read-only, and the signature is the node’s verdict, not this page’s.',
    'history.version': 'Version {number}',
    'history.signed': 'signed {when}',
    'history.signatures.valid': 'The signature is valid',
    'history.signatures.invalid': 'The signature is not valid: the version was changed after it was signed, or was never signed by the org’s root',
    'history.signatures.notChecked': 'The signature was not checked: the version before it is not kept here',
    'history.notKept': 'This node does not keep this version.',
    'history.fork': 'It does not follow the version before it: the history forks here.',
    'history.comparedWith': 'Its changes are counted from version {number}, since the versions between are not kept here.',
    'history.empty': 'The node keeps no version of this org.',
  },
  ja: {
    'about.history': 'ノードが保管している組織の版を、新しい順に見ます。組織の鍵がいつ署名したか、署名が何を示したか、何を変えたかです。読むだけで、署名の判定は、この画面ではなくノードが行います。',
    'history.version': '版 {number}',
    'history.signed': '{when}に署名',
    'history.signatures.valid': '署名は正しいです',
    'history.signatures.invalid': '署名は正しくありません: 署名のあとに版が変えられたか、組織の鍵が署名していません',
    'history.signatures.notChecked': '署名は確かめていません: ひとつ前の版が、このノードにありません',
    'history.notKept': 'このノードは、この版を保管していません。',
    'history.fork': 'ひとつ前の版に続いていません: 組織の変更履歴がここで分かれています。',
    'history.comparedWith': '間の版がこのノードにないため、変更は版 {number} からの分です。',
    'history.empty': 'このノードは、この組織の版を保管していません。',
  },
}
