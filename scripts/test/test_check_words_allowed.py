"""`scripts/check-words.sh` allows two phrases with a word the glossary refuses: デバイスに同期, the theme that follows the machine, and 通知が有効なデバイス,
the heading over the browsers and apps that get notifications.

The owner chose both on 2026-12-25 (docs/glossary.md, "Do not use"). The word alone, for what signs, is still refused. Each case runs a copy
of the script over one file of a tree of its own.
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'check-words.sh'
WEB_JA = 'web/src/i18n/ja/settingsLook.ts'


def run_over(line: str) -> subprocess.CompletedProcess[str]:
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / 'scripts').mkdir()
        shutil.copy(SCRIPT, root / 'scripts' / 'check-words.sh')
        path = root / WEB_JA
        path.parent.mkdir(parents=True)
        path.write_text(f'{line}\n', encoding='utf-8')
        return subprocess.run(['bash', 'scripts/check-words.sh'], cwd=root, capture_output=True, text=True, check=False)


class ThePhrasesTheOwnerChose(unittest.TestCase):
    def test_each_is_allowed(self) -> None:
        for phrase in ('デバイスに同期', '通知が有効なデバイス'):
            with self.subTest(phrase):
                done = run_over(f"a: '{phrase}',")
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)

    def test_the_word_is_refused_in_any_other_text(self) -> None:
        for text in ('このデバイスを登録', 'デバイスと同期', '端末に同期', 'デバイスに同期（このデバイス）', '有効なデバイス'):
            with self.subTest(text):
                done = run_over(f"a: '{text}',")
                self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
                self.assertIn(f'{WEB_JA}:1:', done.stdout)


if __name__ == '__main__':
    unittest.main()
