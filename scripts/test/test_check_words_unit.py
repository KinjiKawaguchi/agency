"""`scripts/check-words.sh` refuses 単位 for a unit of the org, which the screens call チーム, and allows it for what a number is measured in
(docs/glossary.md, "Do not use"). Each case runs a copy of the script over one file of a tree of its own.
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'check-words.sh'
WEB_JA = 'web/src/i18n/ja/unitTasks.ts'
SCREEN_TEXT = (
    WEB_JA,
    'web/public/push-notice.js',
    'docs/install.ja.md',
    'apple/AgencyKit/Sources/AgencyModel/Wording/JaUnitTasks.swift',
    'android/inbox/src/main/resources/agency/inbox/org_ja.json',
    'crates/agency-adapters/src/built_in_plugins/delivery_words.rs',
)


def run_over(line: str, path_in_tree: str = WEB_JA) -> subprocess.CompletedProcess[str]:
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / 'scripts').mkdir()
        shutil.copy(SCRIPT, root / 'scripts' / 'check-words.sh')
        path = root / path_in_tree
        path.parent.mkdir(parents=True)
        path.write_text(f'{line}\n', encoding='utf-8')
        return subprocess.run(['bash', 'scripts/check-words.sh'], cwd=root, capture_output=True, text=True, check=False)


class AUnitOfTheOrg(unittest.TestCase):
    def test_is_refused_wherever_a_screen_takes_its_text_from(self) -> None:
        for path in SCREEN_TEXT:
            with self.subTest(path):
                done = run_over('"a": "この単位には、タスクがありません"', path)
                self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
                self.assertIn(f'{path}:1:', done.stdout)

    def test_is_refused_in_the_forms_a_screen_would_write(self) -> None:
        for text in ('単位', 'この単位は', '上の単位', '単位「web」', '単位ごと', '単位を選んでください', '付いている単位: '):
            with self.subTest(text):
                done = run_over(f"a: '{text}',")
                self.assertEqual(done.returncode, 1, done.stdout + done.stderr)


class AMeasure(unittest.TestCase):
    def test_keeps_the_word(self) -> None:
        phrases = (
            '単位はミリ秒',
            '単位は秒です。',
            '単位はパーセントです。',
            '単位は件数などの数です。',
            '単位は ${currency} です。',
            '単位は \\(currency) です。',
            '単位のない数です。',
            '（単位: 件、高いほどよい）',
            'KPI の単位はそれに合うもの',
            'ドル単位に切り上げる',
            'static let durationLabel = "単位"',
            '"goal.kpi.unit": "単位",',
        )
        for phrase in phrases:
            with self.subTest(phrase):
                done = run_over(phrase)
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)


if __name__ == '__main__':
    unittest.main()
