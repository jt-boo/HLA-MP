"""Run the workspace's Rust tests with every test binary at once (HM-225).

    python tools/cargo_test_parallel.py              # like cargo test --workspace --no-fail-fast
    python tools/cargo_test_parallel.py -p hlamp-bot # cargo arguments pass through
    python tools/cargo_test_parallel.py --jobs 4     # at most 4 binaries at a time

`cargo test` runs its test binaries one after another; only the tests inside
one binary run side by side. Most of the slow binaries wait on timers, not the
CPU, so running them together brings the wall time down to about the slowest
single binary. This builds the tests the way `cargo test` does
(`cargo test --no-run`), then starts each test binary from its package folder
with the variables cargo would set (`CARGO`, `CARGO_MANIFEST_DIR`), plus the
doc tests (`cargo test --doc`) as one more job. It prints one line per binary
as it ends, the whole output of any binary that failed, and a total. The exit
code is 0 only when the build and every binary passed. It needs only Python 3.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor, as_completed

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESULT = re.compile(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored')


def test_binaries(json_lines):
    """The test executables in `cargo test --no-run --message-format=json` output:
    a list of dicts with exe, dir (the package folder) and name (the target's
    source file relative to the repo)."""
    seen, found = set(), []
    for line in json_lines:
        line = line.strip()
        if not line.startswith('{'):
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get('reason') != 'compiler-artifact' or not msg.get('executable'):
            continue
        if not (msg.get('profile') or {}).get('test'):
            continue
        exe = msg['executable']
        if exe in seen:
            continue
        seen.add(exe)
        src = msg.get('target', {}).get('src_path', exe)
        try:
            name = os.path.relpath(src, ROOT).replace(os.sep, '/')
        except ValueError:
            name = src
        found.append(dict(exe=exe, dir=os.path.dirname(msg['manifest_path']), name=name))
    return found


def linked_paths(json_lines):
    """The folders build scripts asked to link from (`cargo:rustc-link-search`).
    cargo puts them on PATH when it runs the tests, so a DLL found there at
    build time (steam_api64.dll for steam-probe) is found at run time too."""
    paths = []
    for line in json_lines:
        line = line.strip()
        if not line.startswith('{'):
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get('reason') != 'build-script-executed':
            continue
        for p in msg.get('linked_paths') or []:
            kind, sep, rest = p.partition('=')
            if sep and kind in ('native', 'dependency', 'crate', 'framework', 'all'):
                p = rest
            if p and p not in paths:
                paths.append(p)
    return paths


def tally(output):
    """(passed, failed, ignored, ok) summed over every `test result:` line;
    ok is False when a line says FAILED or no line is found."""
    passed = failed = ignored = 0
    ok, any_line = True, False
    for m in RESULT.finditer(output):
        any_line = True
        passed += int(m.group(2))
        failed += int(m.group(3))
        ignored += int(m.group(4))
        ok = ok and m.group(1) == 'ok'
    return passed, failed, ignored, ok and any_line


def run_job(job, env_base):
    env = dict(env_base)
    env['CARGO_MANIFEST_DIR'] = job.get('dir', ROOT)
    if job.get('exe'):
        # cargo puts the test's own folder on PATH so DLLs beside it are found.
        env['PATH'] = os.pathsep.join([os.path.dirname(job['cmd'][0]), env.get('PATH', '')])
    start = time.monotonic()
    try:
        p = subprocess.run(job['cmd'], cwd=job.get('dir', ROOT), env=env,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                           text=True, encoding='utf-8', errors='replace')
        out, code = p.stdout, p.returncode
    except OSError as e:
        out, code = 'could not start: %s\n' % e, -1
    return job, out, code, time.monotonic() - start


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--jobs', type=int, default=os.cpu_count() or 4,
                    help='binaries run at once (default: the number of CPUs)')
    ap.add_argument('--no-doc', action='store_true', help='skip the doc tests')
    args, cargo_args = ap.parse_known_args(argv)
    if cargo_args and cargo_args[0] == '--':
        cargo_args = cargo_args[1:]
    if not any(a in ('-p', '--package', '--workspace') or a.startswith('--package=')
               for a in cargo_args):
        cargo_args = ['--workspace'] + cargo_args

    cargo = os.environ.get('CARGO', 'cargo')
    t0 = time.monotonic()
    build = subprocess.run([cargo, 'test', '--no-run', '--message-format=json-render-diagnostics']
                           + cargo_args, cwd=ROOT, stdout=subprocess.PIPE, text=True,
                           encoding='utf-8', errors='replace')
    if build.returncode != 0:
        print('FAIL: the tests did not build (cargo exit %d)' % build.returncode)
        return 1
    lines = build.stdout.splitlines()
    bins = test_binaries(lines)
    built = time.monotonic() - t0

    jobs = [dict(cmd=[b['exe']], dir=b['dir'], name=b['name'], exe=True) for b in bins]
    if not args.no_doc:
        jobs.append(dict(cmd=[cargo, 'test', '--doc'] + cargo_args, dir=ROOT, name='doc tests'))
    print('built in %.1f s; running %d test binaries, %d at a time'
          % (built, len(jobs), args.jobs), flush=True)

    env_base = dict(os.environ, CARGO=cargo)
    env_base['PATH'] = os.pathsep.join(linked_paths(lines) + [env_base.get('PATH', '')])
    total = [0, 0, 0]
    failures = []
    with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        futs = [pool.submit(run_job, j, env_base) for j in jobs]
        for fut in as_completed(futs):
            job, out, code, secs = fut.result()
            passed, failed, ignored, ok = tally(out)
            if job['name'] == 'doc tests' and not RESULT.search(out) and code == 0:
                ok = True  # no library has doc tests to run
            ok = ok and code == 0
            total[0] += passed
            total[1] += failed
            total[2] += ignored
            print('%-4s %6.1f s  %s (%d passed, %d failed)'
                  % ('ok' if ok else 'FAIL', secs, job['name'], passed, failed), flush=True)
            if not ok:
                failures.append((job['name'], out, code))

    for name, out, code in failures:
        print('\n===== %s (exit %d) =====\n%s' % (name, code, out.rstrip()))
    print('\n%s: %d passed, %d failed, %d ignored in %d binaries; %.1f s in all (%.1f s building)'
          % ('FAIL' if failures else 'PASS', total[0], total[1], total[2], len(jobs),
             time.monotonic() - t0, built))
    if failures:
        print('failed: ' + ', '.join(f[0] for f in failures))
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
