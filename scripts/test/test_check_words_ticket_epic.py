"""`scripts/check-words.sh` keeps `ticket` and `epic` out of what the Android English screens say (agency#1618).

The glossary names the owner's words Task and Project; the API and the code still say `tickets` and `epic`, and those names sit in the same
files as the text: an element's name attribute in `strings.xml`, a key of `en.json`. So the check reads the text of an element or the value of a
key only. Each case runs a copy of the script over a small tree of its own.
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'check-words.sh'
STRINGS = 'android/app/src/main/res/values/strings.xml'
STRINGS_EN = 'android/app/src/main/res/values-en/strings.xml'
INBOX_JSON = 'android/inbox/src/main/resources/agency/inbox/en.json'
WEB_EN = 'web/src/i18n/en/screens.ts'


def resources(*lines: str) -> str:
    return '<resources>\n' + ''.join(f'    {line}\n' for line in lines) + '</resources>\n'


class CheckWords(unittest.TestCase):
    def run_over(self, files: dict[str, str]) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'scripts').mkdir()
            shutil.copy(SCRIPT, root / 'scripts' / 'check-words.sh')
            for name, text in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding='utf-8')
            return subprocess.run(['bash', 'scripts/check-words.sh'], cwd=root, capture_output=True, text=True, check=False)

    def assertClean(self, files: dict[str, str]) -> None:
        done = self.run_over(files)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)

    def assertFlagged(self, files: dict[str, str], where: str) -> None:
        done = self.run_over(files)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn(where, done.stdout)


class InStringsXml(CheckWords):
    def test_a_text_that_says_ticket_is_flagged_with_its_line(self) -> None:
        self.assertFlagged({STRINGS: resources('<string name="a">Fine</string>', '<string name="b">Open the ticket</string>')}, f'{STRINGS}:3:')

    def test_a_text_that_says_epic_in_another_case_or_as_a_plural_is_flagged(self) -> None:
        self.assertFlagged({STRINGS: resources('<string name="a">Epic</string>')}, f'{STRINGS}:2:')
        self.assertFlagged({STRINGS: resources('<string name="a">All TICKETS</string>')}, f'{STRINGS}:2:')

    def test_the_english_resource_folder_is_read_too(self) -> None:
        self.assertFlagged({STRINGS_EN: resources('<string name="a">Open the ticket</string>')}, f'{STRINGS_EN}:2:')

    def test_the_name_of_an_element_is_not_text(self) -> None:
        self.assertClean({STRINGS: resources('<string name="ticket_title">Task</string>', '<string-array name="epic_children">', '<item>Sub-task</item>', '</string-array>')})

    def test_a_word_that_only_contains_the_word_is_not_the_word(self) -> None:
        self.assertClean({STRINGS: resources('<string name="a">The epicenter of the page</string>')})

    def test_a_word_that_ends_in_the_word_is_not_the_word(self) -> None:
        self.assertClean({STRINGS: resources('<string name="a">Subticket</string>')})

    def test_a_comment_is_not_text_on_one_line_or_across_lines(self) -> None:
        self.assertClean({STRINGS: resources('<!-- a ticket -->', '<!--', '    an epic', '-->', '<string name="a">Task</string>')})

    def test_a_commented_out_element_is_not_text(self) -> None:
        self.assertClean({STRINGS: resources('<!-- <string name="a">An epic</string> -->', '<string name="b">Task</string>')})

    def test_a_one_line_comment_does_not_hide_the_lines_after_it(self) -> None:
        self.assertFlagged({STRINGS: resources('<!-- a note -->', '<string name="a">An epic</string>')}, f'{STRINGS}:3:')

    def test_a_line_after_a_comment_keeps_its_number(self) -> None:
        text = resources('<!--', '    an epic', '-->', '<string name="a">An epic</string>')
        self.assertFlagged({STRINGS: text}, f'{STRINGS}:5:')

    def test_the_words_it_already_forbade_are_still_forbidden(self) -> None:
        self.assertFlagged({STRINGS: resources('<string name="a">Ask the server</string>')}, f'{STRINGS}:2:')


class InJson(CheckWords):
    def test_a_value_that_says_ticket_is_flagged_with_its_line(self) -> None:
        self.assertFlagged({INBOX_JSON: '{\n  "title": "Inbox",\n  "note": "Open the ticket"\n}\n'}, f'{INBOX_JSON}:3:')

    def test_a_key_is_not_text(self) -> None:
        self.assertClean({INBOX_JSON: '{\n  "ticket.title": "Task",\n  "epic.children": "Sub-tasks"\n}\n'})

    def test_a_value_after_a_key_on_one_line_is_read(self) -> None:
        self.assertFlagged({INBOX_JSON: '{"ticket": "Fine", "note": "An epic"}\n'}, f'{INBOX_JSON}:1:')
        self.assertClean({INBOX_JSON: '{"ticket": "Task", "epic": "Project"}\n'})

    def test_a_value_that_holds_a_colon_is_still_read(self) -> None:
        self.assertFlagged({INBOX_JSON: '{\n  "note": "Note: the ticket"\n}\n'}, f'{INBOX_JSON}:2:')


class OutsideAndroid(CheckWords):
    def test_the_web_catalog_is_not_matched_here(self) -> None:
        self.assertClean({WEB_EN: "export const screens = { ticketTitle: 'Task', epic: 'Project' }\n"})


if __name__ == '__main__':
    unittest.main()
