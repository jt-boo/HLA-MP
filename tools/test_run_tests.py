"""Tests for tools/run_tests.py with a fake runner (HM-226).

    python tools/test_run_tests.py
"""
import os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run_tests  # noqa: E402


class Suites(unittest.TestCase):
    def test_finds_the_repo_suites(self):
        suites = run_tests.python_suites()
        for name in ('tools/test_mapkeys.py', 'tools/test_routedraft.py',
                     'tools/test_cargo_test_parallel.py', 'tools/test_run_tests.py'):
            self.assertIn(name, suites)
        self.assertEqual(suites, sorted(suites))

    def test_only_test_files(self):
        with tempfile.TemporaryDirectory() as d:
            for name in ('test_b.py', 'test_a.py', 'mapkeys.py', 'test_c.txt'):
                open(os.path.join(d, name), 'w').close()
            names = [os.path.basename(p) for p in run_tests.python_suites(d)]
        self.assertEqual(names, ['test_a.py', 'test_b.py'])


class Steps(unittest.TestCase):
    def test_rust_first_then_suites(self):
        plan = run_tests.steps()
        self.assertTrue(plan[0][0].startswith('rust'))
        self.assertEqual(plan[0][1][1:], ['tools/cargo_test_parallel.py'])
        self.assertTrue(all(label.startswith('python: ') for label, _ in plan[1:]))
        self.assertIn('tools/test_mapkeys.py', [argv[1] for _, argv in plan[1:]])

    def test_jobs_passed_to_rust(self):
        self.assertEqual(run_tests.steps(jobs=3)[0][1][-2:], ['--jobs', '3'])


class Run(unittest.TestCase):
    def test_runs_every_step_after_a_failure(self):
        ran = []
        plan = [('a', ['a']), ('b', ['b']), ('c', ['c'])]
        results = run_tests.run_steps(plan, lambda argv: ran.append(argv[0]) or (1 if argv[0] == 'a' else 0))
        self.assertEqual(ran, ['a', 'b', 'c'])
        self.assertEqual([r[1] for r in results], [False, True, True])
        lines, code = run_tests.summary(results)
        self.assertEqual(code, 1)
        self.assertIn('2 of 3 steps passed', lines)

    def test_all_pass(self):
        lines, code = run_tests.summary([('a', True, 0.1), ('b', True, 0.2)])
        self.assertEqual(code, 0)
        self.assertIn('2 of 2 steps passed', lines)

    def test_nothing_ran_fails(self):
        self.assertEqual(run_tests.summary([])[1], 1)


if __name__ == '__main__':
    unittest.main()
