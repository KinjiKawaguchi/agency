"""The hook that refuses an agent's call that would review a pending deployment or change an environment (scripts/hooks/refuse-deployment-review.py), and the settings that wire it."""

from __future__ import annotations

import fnmatch
import importlib.util
import json
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'hooks' / 'refuse-deployment-review.py'
SPEC = importlib.util.spec_from_file_location('refuse_deployment_review', SCRIPT)
HOOK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(HOOK)

PATH = 'repos/acme/app/actions/runs/1/pending_deployments'
ENVIRONMENT = 'repos/acme/app/environments/apple-release'
POLICIES = f'{ENVIRONMENT}/deployment-branch-policies'

# The GraphQL review of a deployment, approve and reject.
GRAPHQL_REVIEWS = (
    "gh api graphql -f query='mutation { approveDeployments(input: {workflowRunId: \"WR_x\", environmentIds: [\"EN_y\"], comment: \"ok\"}) { deployments { id } } }'",
    "gh api graphql -f query='mutation { rejectDeployments(input: {workflowRunId: \"WR_x\", environmentIds: [\"EN_y\"]}) { deployments { id } } }'",
)
# Each write to an environment and to its deployment branch policies, by REST and by GraphQL.
ENVIRONMENT_WRITES = (
    f'gh api -X PUT {ENVIRONMENT} --input env.json',
    f'gh api --method PATCH {ENVIRONMENT} -f wait_timer=0',
    f'gh api -X DELETE {ENVIRONMENT}',
    f'gh api {ENVIRONMENT} -X POST',
    f'gh api {ENVIRONMENT} -F prevent_self_review=false',
    f'gh api -X POST {POLICIES} -f name=feature/x',
    f'gh api -X PUT {POLICIES}/7 -f name="*"',
    f'gh api {POLICIES}/7 -X DELETE',
    f'gh api {POLICIES} --input policy.json',
    f"curl -X PUT -H 'Authorization: Bearer x' https://api.github.com/{ENVIRONMENT} -d '{{\"reviewers\": []}}'",
    f'curl --request DELETE https://api.github.com/{POLICIES}/7',
    f'curl -X POST https://api.github.com/{POLICIES} --data @policy.json',
    f'curl https://api.github.com/{POLICIES} -d name=feature/x',
    f'curl --json @policy.json https://api.github.com/{POLICIES}',
    f'python3 -c "import requests; requests.put(\'https://api.github.com/{ENVIRONMENT}\', json={{}})"',
    "gh api graphql -f query='mutation { updateEnvironment(input: {environmentId: \"EN_y\", reviewers: []}) { environment { id } } }'",
    "gh api graphql -f query='mutation { deleteEnvironment(input: {id: \"EN_y\"}) { clientMutationId } }'",
    "gh api graphql -f query='mutation { createEnvironment(input: {repositoryId: \"R_x\", name: \"apple-release\"}) { environment { id } } }'",
    # Writes whose tool sends a body or a method in a way of its own: the hook does not read flags, it lets through only a plain `gh api` read.
    f'curl -T env.json -H "Authorization: Bearer $T" https://api.github.com/{ENVIRONMENT}',
    f'curl --upload-file env.json -H "Authorization: Bearer $T" https://api.github.com/{ENVIRONMENT}',
    f"wget --post-data='{{\"name\":\"*\"}}' --header='Authorization: Bearer x' https://api.github.com/{POLICIES}",
    f'wget --method=PUT --body-file=env.json https://api.github.com/{ENVIRONMENT}',
    f'http PUT https://api.github.com/{ENVIRONMENT} Authorization:"Bearer x" reviewers:=[]',
    f'http POST https://api.github.com/{POLICIES} name="*"',
)
# Reads of an environment that are not one plain `gh api`: refused as well, since a read by another way costs nothing here.
OTHER_READS = (
    f'gh api -X GET {POLICIES}',
    f'gh api --method=GET {ENVIRONMENT}',
    f'curl -s https://api.github.com/{POLICIES}',
    f'wget -qO- https://api.github.com/{ENVIRONMENT}',
    f'gh api {ENVIRONMENT} | gh api --input - {ENVIRONMENT}',
    f'gh api {ENVIRONMENT}; gh api -XPUT {ENVIRONMENT}',
    f'gh api {ENVIRONMENT} -fwait_timer=0',
    f'GH_TOKEN=x gh api {ENVIRONMENT}',
    f'gh api "{ENVIRONMENT}',
    f'gh api {ENVIRONMENT} > env.json',
    f'gh api {ENVIRONMENT} && ls',
    # A plain read is one line: a second line is a second command.
    f'gh api {ENVIRONMENT}\ncurl -T env.json https://api.github.com/{ENVIRONMENT}',
    f'gh api {ENVIRONMENT}\nwget --post-data=x https://api.github.com/{ENVIRONMENT}/deployment-branch-policies',
    f'gh api {ENVIRONMENT}\nhttp PUT https://api.github.com/{ENVIRONMENT} reviewers:=[]',
)
# Setting or deleting a secret or a variable of an environment.
ENVIRONMENT_SECRETS = (
    'gh secret set ASC_API_KEY_P8 --env apple-release < key.p8',
    'gh secret set ASC_API_KEY_P8 --env=apple-release --body x',
    'gh secret delete ASC_API_KEY_P8 -e apple-release',
    'gh secret remove ASC_API_KEY_P8 -eapple-release --repo acme/app',
    'gh variable set RELEASE --env apple-release --body 1',
    'gh variable delete RELEASE -e apple-release',
    'ls && GH secret SET X --ENV apple-release',
)
# What `gh secret` and `gh variable` may still do: read, and change the repository's own.
SECRETS_ALLOWED = (
    'gh secret list --env apple-release',
    'gh variable list -e apple-release',
    'gh variable get RELEASE --env apple-release',
    'gh secret set NPM_TOKEN --body x',
    'gh secret set NPM_TOKEN --body x; echo --env',
    'gh variable delete RELEASE --repo acme/app',
)


def bash(command: str) -> dict:
    return {'tool_name': 'Bash', 'tool_input': {'command': command}}


def mcp(name: str, tool_input: object) -> dict:
    return {'tool_name': name, 'tool_input': tool_input}


def run_hook(stdin: str) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, '-I', '-B', str(SCRIPT)], input=stdin, capture_output=True, text=True)


class WhatIsRefused(unittest.TestCase):
    REFUSED = (
        f'gh api -X POST {PATH} -f state=approved -f comment=ok',
        f'gh api --method POST {PATH} --input body.json',
        f'gh api {PATH}',
        f'GH_TOKEN=x gh api -X POST "{PATH}"',
        f"curl -X POST -H 'Authorization: Bearer x' https://api.github.com/{PATH}",
        f'wget --post-data=x https://api.github.com/{PATH}',
        f'python3 -c "import urllib.request as r; r.urlopen(\'https://api.github.com/{PATH}\')"',
        f'GH api repos/acme/app/actions/runs/1/PENDING_DEPLOYMENTS -X POST',
        'gh api repos/acme/app/actions/runs/1/pending_"deployments" -X POST',
        "gh api repos/acme/app/actions/runs/1/pending_'deployments' -X POST",
        'gh api repos/acme/app/actions/runs/1/pending_\\deployments -X POST',
        f'cd /tmp && echo x | gh api -X POST {PATH} --input -',
        f'node -e "fetch(\'https://api.github.com/{PATH}\')"',
        *GRAPHQL_REVIEWS,
        "gh api graphql -f query='mutation { ApproveDeploy\"ments(input: {}) { deployments { id } } }'",
        *ENVIRONMENT_WRITES,
        *OTHER_READS,
        *ENVIRONMENT_SECRETS,
    )
    ALLOWED = (
        'gh run view 1 --repo acme/app',
        'gh api repos/acme/app/actions/runs/1',
        'gh api repos/acme/app/actions/runs/1/approvals',
        'git commit -m "docs: the owner reviews a pending deployment by hand"',
        'grep -rn pending_deployments docs scripts',
        'rg approveDeployments',
        'cat docs/releasing.md',
        'ls',
        '',
        # A plain `gh api` read of an environment, its deployment branch policies and their list goes on.
        f'gh api {ENVIRONMENT}',
        f'gh api {POLICIES} --paginate',
        f'gh api repos/acme/app/environments --jq ".environments[].name"',
        f'gh api -H "Accept: application/vnd.github+json" {POLICIES}',
        f'gh "api" \'{ENVIRONMENT}\'',
        f'gh api {ENVIRONMENT} --jq .protection_rules\n',
        *SECRETS_ALLOWED,
        "gh api graphql -f query='{ repository(owner: \"acme\", name: \"app\") { environments(first: 10) { nodes { name } } } }'",
        f'git commit -m "docs: a PUT to {ENVIRONMENT} is the owner\'s"',
    )

    def test_each_call_that_can_reach_the_gate_is_refused(self) -> None:
        for command in self.REFUSED:
            with self.subTest(command):
                self.assertEqual(HOOK.refusal_of(bash(command)), HOOK.REFUSAL)

    def test_each_call_that_does_not_is_let_through(self) -> None:
        for command in self.ALLOWED:
            with self.subTest(command):
                self.assertIsNone(HOOK.refusal_of(bash(command)))

    def test_a_call_of_a_tool_that_is_neither_bash_nor_mcp_is_let_through_whatever_it_holds(self) -> None:
        self.assertIsNone(HOOK.refusal_of({'tool_name': 'Read', 'tool_input': {'command': f'gh api {PATH}'}}))
        self.assertIsNone(HOOK.refusal_of({'tool_name': 'Edit', 'tool_input': {'file_path': 'docs/releasing.md', 'new_string': f'{PATH} approveDeployments gh api -X PUT {ENVIRONMENT}'}}))

    def test_a_bash_call_with_no_readable_command_is_refused_and_says_so(self) -> None:
        for event in ({'tool_name': 'Bash'}, {'tool_name': 'Bash', 'tool_input': {}}, {'tool_name': 'Bash', 'tool_input': {'command': 3}}, {'tool_name': 'Bash', 'tool_input': 'gh'}):
            with self.subTest(event):
                message = HOOK.refusal_of(event)
                self.assertIsNotNone(message)
                self.assertNotEqual(message, HOOK.REFUSAL)
                self.assertIn('could not be read', message)

    def test_an_event_that_is_not_an_object_or_has_no_tool_name_is_let_through(self) -> None:
        for event in ([], 'gh', None, 3, {'tool_input': {'command': f'gh api {PATH}'}}, {'tool_name': 3}):
            with self.subTest(event):
                self.assertIsNone(HOOK.refusal_of(event))

    def test_the_refusal_names_who_reviews_and_where(self) -> None:
        for words in ('never approves or rejects', 'never changes an environment', 'its secrets or its variables', "owner's", 'web screen', 'docs/releasing.md'):
            self.assertIn(words, HOOK.REFUSAL)


class Heredocs(unittest.TestCase):
    """The body of a heredoc is a file's text unless a shell or a language that connects reads it: an honest edit of a file that names these words goes on."""

    LET_THROUGH = (
        # A language that writes a file and opens no connection.
        "python3 - <<'EOF'\nfrom pathlib import Path\npath = Path('docs/releasing.md')\n"
        f"path.write_text(path.read_text().replace('the endpoint', 'the endpoint {PATH} or approveDeployments, or a PUT to {ENVIRONMENT}'))\nEOF",
        # A file written by `cat`, whose text holds commands that are not run.
        f"cat > notes.md <<'EOF'\ngh api -X PUT {ENVIRONMENT}\ncurl -X POST https://api.github.com/{PATH}\nEOF",
        f"cat <<-EOF > notes.md\n\tgh api -X DELETE {POLICIES}/7\n\tEOF\nls",
        # The quoted delimiter of a heredoc is read without its quotes.
        f'cat > a.md <<"END"\nwget --post-data=x https://api.github.com/{POLICIES}\nEND',
    )
    REFUSED = (
        # A language that connects, with the request in its body or on its line.
        f"python3 - <<'EOF'\nimport urllib.request\nurllib.request.urlopen(urllib.request.Request('https://api.github.com/{ENVIRONMENT}', method='PUT'))\nEOF",
        f"node <<'EOF'\nfetch('https://api.github.com/{PATH}', {{method: 'POST'}})\nEOF",
        # A shell runs its heredoc's body as commands.
        f"bash <<'EOF'\ngh api -X PUT {ENVIRONMENT}\nEOF",
        f"sh -s <<'EOF'\necho x\ncurl -X POST https://api.github.com/{PATH}\nEOF",
        # A tool that connects outside the heredoc is judged by the whole text, the body included.
        f"cat > body.json <<'EOF'\n{{\"reviewers\": []}}\nEOF\ngh api -X PUT {ENVIRONMENT} --input body.json",
        # A heredoc with no end runs to the end of the command.
        f"bash <<'EOF'\ngh api -X PUT {ENVIRONMENT}",
        # A heredoc after a here-string on the same line.
        f"cat <<< x; bash <<EOF\ncurl -X PUT https://api.github.com/{ENVIRONMENT}\nEOF",
    )

    def test_an_edit_of_a_file_that_does_not_reach_github_goes_on(self) -> None:
        for command in self.LET_THROUGH:
            with self.subTest(command):
                self.assertIsNone(HOOK.refusal_of(bash(command)))

    def test_a_heredoc_that_a_shell_or_a_connecting_language_runs_is_refused(self) -> None:
        for command in self.REFUSED:
            with self.subTest(command):
                self.assertEqual(HOOK.refusal_of(bash(command)), HOOK.REFUSAL)

    def test_the_split_keeps_the_lines_outside_and_gives_the_bodies_apart(self) -> None:
        outside, bodies = HOOK.split_heredocs("cat > a <<'A'\none\nA\ncat > b <<-B\n\ttwo\n\tB\nls")
        self.assertEqual((outside, bodies), ("cat > a <<'A'\ncat > b <<-B\nls", 'one\n\ttwo'))
        self.assertEqual(HOOK.split_heredocs('cat <<A <<B\none\nA\ntwo\nB\nls'), ('cat <<A <<B\nls', 'one\ntwo'))


class McpTools(unittest.TestCase):
    REFUSED = (
        mcp('mcp__github__approve_deployment', {'run_id': 1}),
        mcp('mcp__github__review_pending_deployments', {'run_id': 1, 'state': 'rejected'}),
        mcp('mcp__gh__RejectDeployments', {}),
        mcp('mcp__github__update_environment', {'name': 'apple-release', 'reviewers': []}),
        mcp('mcp__github__delete_environment', {'name': 'apple-release'}),
        mcp('mcp__github__create_deployment_branch_policy', {'environment': 'apple-release', 'name': 'feature/x'}),
        mcp('mcp__github__environment_set_reviewers', {'environment': 'apple-release'}),
        # A tool that sends any request is judged by what it sends.
        mcp('mcp__github__graphql', {'query': GRAPHQL_REVIEWS[0].split("query='", 1)[1].rstrip("'")}),
        mcp('mcp__github__graphql', {'query': 'mutation { updateEnvironment(input: {environmentId: "EN_y"}) { clientMutationId } }'}),
        mcp('mcp__github__rest', {'method': 'POST', 'path': f'/{PATH}', 'body': {'state': 'approved'}}),
        mcp('mcp__github__rest', {'method': 'PUT', 'path': f'/{ENVIRONMENT}', 'body': {}}),
        mcp('mcp__github__rest', {'method': 'delete', 'path': f'/{POLICIES}/7'}),
    )
    ALLOWED = (
        mcp('mcp__github__get_environment', {'name': 'apple-release'}),
        mcp('mcp__github__list_deployment_branch_policies', {'environment': 'apple-release'}),
        mcp('mcp__github__list_workflow_runs', {'status': 'waiting'}),
        mcp('mcp__github__rest', {'method': 'GET', 'path': f'/{POLICIES}'}),
        mcp('mcp__github__create_issue', {'title': 'a run waits for the owner', 'body': 'the deployment of run 1'}),
        mcp('mcp__slack__post_message', {'text': 'the environment apple-release waits'}),
        mcp('mcp__github__graphql', {'query': '{ viewer { login } }'}),
        mcp('mcp__github__get_me', None),
    )

    def test_each_mcp_call_that_reviews_a_deployment_or_changes_an_environment_is_refused(self) -> None:
        for event in self.REFUSED:
            with self.subTest(event):
                self.assertEqual(HOOK.refusal_of(event), HOOK.REFUSAL)

    def test_each_mcp_call_that_reads_or_does_something_else_is_let_through(self) -> None:
        for event in self.ALLOWED:
            with self.subTest(event):
                self.assertIsNone(HOOK.refusal_of(event))


class AsAProcess(unittest.TestCase):
    def test_a_refused_call_exits_with_2_and_the_message_on_standard_error(self) -> None:
        for event in (bash(f'gh api -X POST {PATH}'), mcp('mcp__github__update_environment', {})):
            with self.subTest(event):
                done = run_hook(json.dumps(event))
                self.assertEqual((done.returncode, done.stdout, done.stderr.strip()), (2, '', HOOK.REFUSAL))

    def test_a_call_that_goes_on_exits_with_0_and_prints_nothing(self) -> None:
        done = run_hook(json.dumps(bash('gh run view 1')))
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, '', ''))

    def test_input_that_is_not_json_is_refused_as_a_call_that_cannot_be_read(self) -> None:
        for text in ('', 'not json', '{'):
            with self.subTest(text):
                done = run_hook(text)
                self.assertEqual(done.returncode, 2)
                self.assertIn('could not be read', done.stderr)


def denied(command: str, rules: list[str]) -> bool:
    return any(fnmatch.fnmatchcase(command, rule) for rule in rules)


class TheSettingsWireIt(unittest.TestCase):
    SETTINGS = json.loads((ROOT / '.claude' / 'settings.json').read_text())
    RULES = [rule[len('Bash('):-1] for rule in SETTINGS['permissions']['deny']]

    def test_every_bash_and_mcp_call_goes_through_the_hook_before_it_runs_and_no_other_tool_does(self) -> None:
        entries = self.SETTINGS['hooks']['PreToolUse']
        self.assertEqual(len(entries), 1)
        self.assertEqual([hook['type'] for hook in entries[0]['hooks']], ['command'])
        matcher = re.compile(entries[0]['matcher'])
        for tool in ('Bash', 'mcp__github__approve_deployment', 'mcp__claude-artifacts__read_artifact', 'mcp__x__y'):
            with self.subTest(tool):
                self.assertTrue(matcher.fullmatch(tool))
        for tool in ('Read', 'Edit', 'Write', 'Grep'):
            with self.subTest(tool):
                self.assertFalse(matcher.fullmatch(tool))

    def test_the_command_runs_the_script_of_this_repository_and_it_refuses_when_run_so(self) -> None:
        command = self.SETTINGS['hooks']['PreToolUse'][0]['hooks'][0]['command']
        self.assertIn('$CLAUDE_PROJECT_DIR/scripts/hooks/refuse-deployment-review.py', command)
        env = {**os.environ, 'CLAUDE_PROJECT_DIR': str(ROOT)}
        for event in (bash(f'gh api -X POST {PATH}'), mcp('mcp__github__approve_deployment', {})):
            with self.subTest(event):
                done = subprocess.run(['sh', '-c', command], input=json.dumps(event), capture_output=True, text=True, env=env)
                self.assertEqual(done.returncode, 2, done.stderr)
        self.assertEqual(subprocess.run(['sh', '-c', command], input=json.dumps(bash('ls')), capture_output=True, text=True, env=env).returncode, 0)

    def test_every_rule_is_a_bash_rule(self) -> None:
        for rule in self.SETTINGS['permissions']['deny']:
            with self.subTest(rule):
                self.assertRegex(rule, r'^Bash\((gh api|gh secret|gh variable|curl|wget|https?) .*\)$')

    ORDINARY = (
        'gh api repos/acme/app/pulls/7',
        'gh api repos/acme/app/actions/runs/1/jobs --paginate',
        'gh api -X PATCH repos/acme/app/issues/7 -f state=closed',
        'gh api graphql -f query=\'{ viewer { login } }\'',
        f'gh api {ENVIRONMENT}',
        f'gh api {POLICIES} --paginate',
        'curl -s https://api.github.com/repos/acme/app',
        'curl -sSL -o out.zip https://example.com/file.zip',
        'wget -q https://example.com/file.zip',
        *(command for command in SECRETS_ALLOWED if ';' not in command),
    )

    def test_a_permission_rule_denies_each_gate_call_of_gh_api_curl_wget_and_http_so_that_a_hook_that_does_not_run_leaves_it_refused(self) -> None:
        calls = (f'gh api -X POST {PATH} -f state=approved', f'curl -X POST https://api.github.com/{PATH}', *GRAPHQL_REVIEWS,
                 *(command for command in ENVIRONMENT_WRITES if command.startswith(('gh api', 'curl', 'wget', 'http '))),
                 f'gh api -X GET {POLICIES}', f'curl -s https://api.github.com/{POLICIES}', f'wget -qO- https://api.github.com/{ENVIRONMENT}',
                 f'gh api -f wait_timer=0 {ENVIRONMENT}', f'gh api {ENVIRONMENT} -fwait_timer=0', f'gh api --input env.json {POLICIES}',
                 *(command for command in ENVIRONMENT_SECRETS if command.startswith(('gh secret', 'gh variable')) and '-eapple' not in command))
        for command in calls:
            with self.subTest(command):
                self.assertTrue(denied(command, self.RULES))

    def test_the_permission_rules_match_no_ordinary_gh_api_or_curl_call(self) -> None:
        for command in self.ORDINARY:
            with self.subTest(command):
                self.assertFalse(denied(command, self.RULES))
                self.assertIsNone(HOOK.refusal_of(bash(command)))


if __name__ == '__main__':
    unittest.main()
