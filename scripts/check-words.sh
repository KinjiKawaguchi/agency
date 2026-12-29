#!/usr/bin/env bash
# Fails when a screen's text uses a word that docs/glossary.md says not to use and that a machine can tell
# apart from a good use: a Japanese or English word with one meaning only. Words that depend on what is
# meant (人 for a participant, 稟議書 for a document) are left to review. The glossary's "Do not use" table
# is the source of the list.
#
# Checked: screen text in the web, Apple and Android catalogs and any Japanese document (docs/*.ja.md). Comment lines are not.
# ticket and epic are checked in the Android English strings only, and only in what a screen says (see ENGLISH_ANDROID).
set -euo pipefail
cd "$(dirname "$0")/.."
shopt -s nullglob

# Japanese. ホスト is allowed only as part of ホスト名 (the public host name), and in two phrases that are not
# about a node or a machine of ours: セルフホスト (Cloudflare's "self-hosted" application type) and
# Apple のサーバー (Apple's own servers). デバイス is allowed only in two phrases: デバイスに同期, the theme that follows
# the machine, and 通知が有効なデバイス, the heading over the browsers and apps that get notifications.
JAPANESE='拠点|コンピュータ|サーバ|ユーザ|ホスト|デバイス|端末|判断のお願い'
# The names the glossary replaced (docs/glossary.md, "Do not use"): 参加者 is メンバー, AI エージェント is エージェント, ルートキー is 組織の鍵,
# リード is リーダー, and so on. リードタイム and 席 in 離席 and 席を外す (being away) are other words, so they are blanked out first.
# The owner's words of 2026-12-02: タスク, 子タスク and プロジェクト, where a Japanese screen or document once said チケット, 子チケット and エピック (the English names are not decided).
JAPANESE="$JAPANESE|チケット|エピック|参加者|閲覧者|持ち主|オーナー|ルート鍵|回復用の|席|申請する人|外部の相談先|代理で答える|依頼|判断待ち|送り先|計画|週の予算|予算の状況|応答時間の予算|main が赤|全体の状況|成果の指標|AI エージェント|ルートキー|リード|会話|秘書"
# English: a computer is a machine, a server is a node, a user is an account, a human, or a member; a chat is a
# conversation, and no agent is a secretary.
ENGLISH='(^|[^A-Za-z])(computer|server|user|host|chat|secretar(y|ie))s?([^A-Za-z]|$)'

# The Android English strings must not say ticket or epic: the screens say task and project (docs/glossary.md, "Tickets and their order"). The API and the
# code still say `tickets` and `epic`, and those names stand in the same files, so only the text is read: an element's text in strings.xml (its tags,
# so its name attribute, and its comments are not), a key's value in a .json file (its keys are not). The web's English catalog is covered by
# web/src/i18n/en/screenWords.test.ts and is not matched here, for its code names are in it.
ENGLISH_ANDROID='(^|[^A-Za-z])(ticket|epic)s?([^A-Za-z]|$)'

failed=0

# 単位 is what a number is measured in. A unit of the org is チーム, so every other use of the word is refused: the phrases of a measure are blanked out first.
# The last two are the labels of the field that picks a measure.
measures_blanked() {
  visible "$1" | sed -E 's/単位は ?(ミリ秒|秒|パーセント|件数|\$\{currency\}|\\\(currency\))//g; s/単位のない数//g; s/（単位: //g; s/KPI の単位//g; s/ドル単位//g; s/durationLabel = "単位"//; s/"goal\.kpi\.unit": "単位"//'
}

# Prints the file's lines with comments and the allowed phrases blanked out, so line numbers still match.
visible() {
  sed -E 's|^[[:space:]]*//.*$||; s/ホスト名//g; s/セルフホスト//g; s/Apple のサーバー//g; s/デバイスに同期//g; s/通知が有効なデバイス//g; s/リードタイム//g; s/離席//g; s/席を外//g' "$1"
}

# Prints what an Android resource file says to a person, line numbers kept: for XML the text between the tags (a comment of one line or of several
# is blanked, then every tag with its attributes; a tag that runs over several lines is not understood), for JSON what follows each key.
texts() {
  case "$1" in
    *.xml) sed -E 's|<!--([^-]\|-[^-])*-->||g; /<!--/,/-->/ s/.*//; s/<[^>]*>//g' "$1" ;;
    *) sed -E 's/"([^"\\]|\\.)*"[[:space:]]*:[[:space:]]*//g' "$1" ;;
  esac
}

check() {
  local file="$1" pattern="$2" label="$3" reader="${4:-visible}" section="${5:-Do not use}"
  if "$reader" "$file" | grep -nEi -- "$pattern" | sed "s|^|$file:|"; then
    echo "  ^ $label: see docs/glossary.md, \"$section\"." >&2
    failed=1
  fi
}

# The owner's own words, which outrank the older names: the costs are 費用, a recovery is 復旧, a seat is 「まだ参加していない人」, the org's plan is 方針, a member's
# session is not a word of a screen, and whose turn it is is never said with 番 (「あなたの返信待ち」). A doc may say a harness's session and a subscription's plan.
OWNER_SCREENS='コスト|相談|プラン|セッション|ポジション|回復|あなたの番'
OWNER_DOCS='コスト|相談|ポジション|回復|あなたの番'

for file in web/src/i18n/ja/*.ts docs/*.ja.md apple/AgencyKit/Sources/AgencyModel/Wording/*.swift apple/AgencyKit/Sources/AgencyWidget/WidgetWording.swift apple/Shared/ja.lproj/*.strings android/*/src/main/res/values-ja*/strings.xml android/*/src/main/resources/agency/*/ja.json; do
  [ -f "$file" ] && check "$file" "$JAPANESE" "a word the glossary does not allow"
  case "$file" in
    docs/*) [ -f "$file" ] && check "$file" "$OWNER_DOCS" "a word the owner dropped" ;;
    *) [ -f "$file" ] && check "$file" "$OWNER_SCREENS" "a word the owner dropped" ;;
  esac
done
# The node's plugins write screen text too, and the notice of a push is outside the web's catalogs.
for file in web/src/i18n/ja/*.ts web/public/push-notice.js docs/*.ja.md apple/AgencyKit/Sources/AgencyModel/Wording/*.swift apple/AgencyKit/Sources/AgencyWidget/WidgetWording.swift apple/Shared/ja.lproj/*.strings android/*/src/main/res/values-ja*/strings.xml android/*/src/main/resources/agency/*/*ja.json crates/agency-adapters/src/built_in_plugins/*.rs; do
  [ -f "$file" ] && check "$file" '単位' "say チーム for a unit of the org" measures_blanked
done
for file in web/src/i18n/en/*.ts android/*/src/main/res/values/strings.xml android/*/src/main/res/values-en*/strings.xml android/*/src/main/resources/agency/*/en.json; do
  [ -f "$file" ] && check "$file" "$ENGLISH" "a word the glossary does not allow"
done

for file in android/*/src/main/res/values/strings.xml android/*/src/main/res/values-en*/strings.xml android/*/src/main/resources/agency/*/en.json; do
  [ -f "$file" ] && check "$file" "$ENGLISH_ANDROID" "say task or project, not ticket or epic" texts "Tickets and their order"
done

exit "$failed"
