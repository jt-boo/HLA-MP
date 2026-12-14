"""Tests for tools/cargo_test_parallel.py on made-up cargo output (HM-225).

    python tools/test_cargo_test_parallel.py
"""
import json, os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cargo_test_parallel as ctp  # noqa: E402

ROOT = ctp.ROOT


def artifact(pkg, src, exe, test=True):
    return json.dumps(dict(
        reason='compiler-artifact',
        manifest_path=os.path.join(ROOT, 'crates', pkg, 'Cargo.toml'),
        target=dict(src_path=os.path.join(ROOT, 'crates', pkg, *src.split('/'))),
        profile=dict(test=test),
        executable=exe))


class Binaries(unittest.TestCase):
    def test_keeps_test_executables_only(self):
        lines = [
            'Compiling hlamp v0.1.0',
            artifact('bot', 'tests/pair.rs', 'C:/t/pair-1.exe'),
            artifact('bot', 'src/main.rs', 'C:/t/hlamp-bot.exe', test=False),
            json.dumps(dict(reason='compiler-artifact', profile=dict(test=False),
                            executable=None, manifest_path='x')),
            artifact('bot', 'tests/pair.rs', 'C:/t/pair-1.exe'),  # fresh repeat
            json.dumps(dict(reason='build-finished', success=True)),
        ]
        bins = ctp.test_binaries(lines)
        self.assertEqual([b['exe'] for b in bins], ['C:/t/pair-1.exe'])
        self.assertEqual(bins[0]['name'], 'crates/bot/tests/pair.rs')
        self.assertEqual(bins[0]['dir'], os.path.join(ROOT, 'crates', 'bot'))

    def test_linked_paths_drop_the_kind(self):
        lines = [json.dumps(dict(reason='build-script-executed',
                                 linked_paths=['native=C:\\a\\lib', 'C:\\b\\out', 'C:\\b\\out']))]
        self.assertEqual(ctp.linked_paths(lines), ['C:\\a\\lib', 'C:\\b\\out'])


class Tally(unittest.TestCase):
    def test_sums_result_lines(self):
        out = ('test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured\n'
               'test result: FAILED. 2 passed; 3 failed; 0 ignored; 0 measured\n')
        self.assertEqual(ctp.tally(out), (7, 3, 1, False))

    def test_ok(self):
        self.assertEqual(ctp.tally('test result: ok. 4 passed; 0 failed; 0 ignored;'),
                         (4, 0, 0, True))

    def test_no_result_line_is_not_ok(self):
        # A binary that crashed before printing (a missing DLL) must not pass.
        self.assertEqual(ctp.tally(''), (0, 0, 0, False))


if __name__ == '__main__':
    unittest.main()
