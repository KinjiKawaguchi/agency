"""Prove a real Gradle build recovers from a Maven repository returning HTTP 503, for a library and for a plugin.

Uses a throwaway project/cache and a loopback repository; no Android SDK is needed.
Only the wrapper distribution is reused. Run through the build resource gate locally.
"""

from contextlib import redirect_stdout
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import io
import os
from pathlib import Path
import tempfile
from threading import Thread
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import gradle_retry

ROOT = Path(__file__).resolve().parents[2]


class Repository(SimpleHTTPRequestHandler):
    def do_GET(self):
        if not self.server.available:
            self.server.failures += 1
            self.send_error(503, 'Forced dependency fetch failure')
        else:
            super().do_GET()

    def log_message(self, *_):
        pass


def repository(directory):
    for port in range(4700, 4800):
        try:
            server = ThreadingHTTPServer(('127.0.0.1', port),
                                         partial(Repository, directory=str(directory)))
            server.available, server.failures = False, 0
            return server
        except OSError:
            continue
    raise RuntimeError('No disposable test port available')


def project(root, port):
    artifact = root / 'repository/test/fixture/plugin/1'
    artifact.mkdir(parents=True)
    (artifact / 'plugin-1.pom').write_text(
        '<project><modelVersion>4.0.0</modelVersion><groupId>test.fixture</groupId>'
        '<artifactId>plugin</artifactId><version>1</version></project>')
    with ZipFile(artifact / 'plugin-1.jar', 'w') as jar:
        jar.writestr('META-INF/MANIFEST.MF', 'Manifest-Version: 1.0\n')
    (root / 'settings.gradle').write_text("rootProject.name = 'fetch-recovery'\n")
    (root / 'build.gradle').write_text('''
buildscript {
    repositories { maven { url 'http://127.0.0.1:PORT/'; allowInsecureProtocol = true } }
    dependencies { classpath 'test.fixture:plugin:1' }
}
tasks.register('verifyFetch') { doLast { println 'FETCH_OK' } }
'''.replace('PORT', str(port)))
    home = root / 'gradle-home'
    home.mkdir()
    wrapper = Path(os.environ.get('GRADLE_USER_HOME', Path.home() / '.gradle')) / 'wrapper'
    if wrapper.is_dir():
        (home / 'wrapper').symlink_to(wrapper.resolve(), target_is_directory=True)
    return home


def plugin_project(root, port):
    """A build whose one plugin comes from the repository through its marker, as com.android.application does from Google."""
    marker = root / 'repository/test/fixture/test.fixture.gradle.plugin/1'
    marker.mkdir(parents=True)
    (marker / 'test.fixture.gradle.plugin-1.pom').write_text(
        '<project><modelVersion>4.0.0</modelVersion><groupId>test.fixture</groupId>'
        '<artifactId>test.fixture.gradle.plugin</artifactId><version>1</version><packaging>pom</packaging>'
        '<dependencies><dependency><groupId>test.fixture</groupId><artifactId>plugin</artifactId>'
        '<version>1</version></dependency></dependencies></project>')
    home = project(root, port)
    (root / 'settings.gradle').write_text('''
pluginManagement { repositories { maven { url 'http://127.0.0.1:PORT/'; allowInsecureProtocol = true } } }
rootProject.name = 'plugin-recovery'
'''.replace('PORT', str(port)))
    (root / 'build.gradle').write_text('''
plugins { id 'test.fixture' version '1' apply false }
tasks.register('verifyFetch') { doLast { println 'FETCH_OK' } }
''')
    return home


class FetchTest(unittest.TestCase):
    def test_real_gradle_recovers_after_repository_failure(self):
        with tempfile.TemporaryDirectory(prefix='gradle-fetch-') as directory:
            root = Path(directory)
            server = repository(root / 'repository')
            home = project(root, server.server_port)
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                self.check_recovery(root, home, server)
            finally:
                server.shutdown()
                server.server_close()
                thread.join()

    def test_real_gradle_waits_out_a_plugin_repository_down_for_two_attempts(self):
        with tempfile.TemporaryDirectory(prefix='gradle-plugin-') as directory:
            root = Path(directory)
            server = repository(root / 'repository')
            home = plugin_project(root, server.server_port)
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                self.check_plugin_recovery(root, home, server)
            finally:
                server.shutdown()
                server.server_close()
                thread.join()

    def check_plugin_recovery(self, root, home, server):
        run = gradle_retry.run
        commands = []

        def attempt(command):
            result = run(command)
            commands.append((command, result[0]))
            # The repository answers 503 to every request of the first two Gradle invocations.
            server.available = len(commands) >= 2
            return result

        summary = root / 'summary'
        with patch.dict(os.environ, GRADLE_USER_HOME=str(home),
                        GITHUB_STEP_SUMMARY=str(summary)), \
                patch.object(gradle_retry, 'run', side_effect=attempt), \
                patch.object(gradle_retry.time, 'sleep') as sleep, \
                redirect_stdout(io.StringIO()) as output:
            status = gradle_retry.main([str(ROOT / 'android/gradlew'), '-p', str(root),
                                       '--no-daemon', '--max-workers=2', '--console=plain',
                                       'verifyFetch'])
        print(output.getvalue(), end='')
        self.assertEqual(status, 0)
        self.assertEqual([code == 0 for _, code in commands], [False, False, True])
        self.assertTrue(all('--refresh-dependencies' not in command for command, _ in commands))
        self.assertEqual([call.args for call in sleep.call_args_list], [(30,), (60,)])
        self.assertGreater(server.failures, 0)
        self.assertIn('was not found in any of the following sources', output.getvalue())
        self.assertIn('FETCH_OK', output.getvalue())
        self.assertIn('Recovered on retry.', summary.read_text())
        gradle_retry.report(f'Forced plugin HTTP 503 recovery passed: attempts={len(commands)}, '
                            f'failed HTTP requests={server.failures}')

    def check_recovery(self, root, home, server):
        run = gradle_retry.run
        attempts = []

        def attempt(command):
            result = run(command)
            attempts.append(result[0])
            # Every HTTP request of the first Gradle invocation gets a 503;
            # recovery starts only once that invocation has actually failed.
            server.available = True
            return result

        summary = root / 'summary'
        with patch.dict(os.environ, GRADLE_USER_HOME=str(home),
                        GITHUB_STEP_SUMMARY=str(summary)), \
                patch.object(gradle_retry, 'run', side_effect=attempt), \
                redirect_stdout(io.StringIO()) as output:
            status = gradle_retry.main([str(ROOT / 'android/gradlew'), '-p', str(root),
                                       '--no-daemon', '--max-workers=2', '--console=plain',
                                       'verifyFetch'])
        print(output.getvalue(), end='')
        self.assertEqual(status, 0)
        self.assertEqual(len(attempts), 2)
        self.assertNotEqual(attempts[0], 0)
        self.assertEqual(attempts[1], 0)
        self.assertGreater(server.failures, 0)
        self.assertIn('503', output.getvalue())
        self.assertIn('FETCH_OK', output.getvalue())
        self.assertIn('Recovered on retry.', summary.read_text())
        gradle_retry.report(f'Forced HTTP 503 recovery passed: attempts={attempts}, '
              f'failed HTTP requests={server.failures}')


if __name__ == '__main__':
    unittest.main()
