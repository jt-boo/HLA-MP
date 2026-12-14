"""Run every test in the repo with one command (HM-226).

    python tools/run_tests.py            # Rust workspace tests, then every tools/test_*.py
    python tools/run_tests.py --jobs 4   # passed on to tools/cargo_test_parallel.py

This is the project's one test command: the work board's `testCommand`, the
check every worker and reviewer runs before a hand-back, and what runs before
a push. It runs the whole Rust workspace through `tools/cargo_test_parallel.py`
(every test binary at once, the format check included; it prints one line per
binary and the whole output only of a binary that failed), then each Python
suite in `tools/` whose name starts with `test_`, so a new suite there is run
without being listed anywhere. Every step runs even after one fails; it ends
with one line per step and exits 0 only when all of them passed. It needs
Python 3 and cargo.
"""
import argparse
import glob
import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = os.path.join(ROOT, 'tools')


def python_suites(tools_dir=TOOLS):
    """The Python test files in tools_dir (test_*.py), sorted by name, as paths
    relative to the repo root with forward slashes."""
    found = sorted(glob.glob(os.path.join(tools_dir, 'test_*.py')))
    return [os.path.relpath(p, ROOT).replace(os.sep, '/') for p in found]


def steps(jobs=None, tools_dir=TOOLS):
    """The (label, argv) pairs to run: the Rust tests first, then each suite."""
    rust = [sys.executable, 'tools/cargo_test_parallel.py']
    if jobs:
        rust += ['--jobs', str(jobs)]
    out = [('rust: cargo test --workspace (parallel)', rust)]
    for suite in python_suites(tools_dir):
        out.append(('python: ' + suite, [sys.executable, suite]))
    return out


def run_steps(plan, run):
    """Runs every step with run(argv) -> exit code, even after a failure.
    Returns a list of (label, passed, seconds)."""
    results = []
    for label, argv in plan:
        print('== ' + label, flush=True)
        start = time.monotonic()
        code = run(argv)
        results.append((label, code == 0, time.monotonic() - start))
    return results


def summary(results):
    """The closing lines and the exit code (0 only when every step passed)."""
    lines = ['== summary']
    for label, passed, secs in results:
        lines.append('%s  %-48s %5.1fs' % ('ok  ' if passed else 'FAIL', label, secs))
    failed = [r for r in results if not r[1]]
    if not results:
        lines.append('FAIL nothing ran')
        return lines, 1
    lines.append('%d of %d steps passed' % (len(results) - len(failed), len(results)))
    return lines, 1 if failed else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--jobs', type=int, default=None,
                    help='at most this many Rust test binaries at once (default: the number of CPUs)')
    args = ap.parse_args(argv)
    results = run_steps(steps(args.jobs), lambda a: subprocess.call(a, cwd=ROOT))
    lines, code = summary(results)
    print('\n'.join(lines))
    return code


if __name__ == '__main__':
    sys.exit(main())
