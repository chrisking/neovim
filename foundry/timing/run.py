#!/usr/bin/env python3
"""Interleaved timing: C reference vs hybrid nvim, each run under a 50x200 pty.
usage: run.py <ref_nvim> <ref_runtime> <new_nvim> <new_runtime> <runs> case...
Prints median and min (ms) per case; for 'startup' the process wall time."""
import os, pty, sys, time, struct, fcntl, termios, select, statistics, tempfile
here = os.path.dirname(os.path.abspath(__file__))
ref, refrt, new, newrt, runs = sys.argv[1:6]
runs = int(runs); cases = sys.argv[6:]
def one(nvim, rt, case):
    out = tempfile.mktemp(prefix='bench-')
    env = dict(os.environ, VIMRUNTIME=rt, BENCH_OUT=out, TERM='xterm-256color',
               HOME=tempfile.mkdtemp(prefix='benchhome-'), XDG_CONFIG_HOME='/nonexistent')
    t0 = time.perf_counter()
    if case == 'startup':
        import subprocess
        subprocess.run([nvim, '--headless', '-u', 'NONE', '-i', 'NONE', '-n', '+qa!'], env=env, check=True)
        return (time.perf_counter() - t0) * 1000
    pid, fd = pty.fork()
    if pid == 0:
        os.execve(nvim, [nvim, '-u', 'NONE', '-i', 'NONE', '-n', '--cmd', f'let g:case="{case}"',
                         '-S', os.path.join(here, 'bench.vim')], env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 50, 200, 0, 0))
    os.kill(pid, 28)  # SIGWINCH
    while True:
        r, _, _ = select.select([fd], [], [], 120)
        if not r: os.kill(pid, 9); raise SystemExit(f'timeout {case}')
        try:
            if not os.read(fd, 65536): break
        except OSError: break
    os.waitpid(pid, 0)
    wall = (time.perf_counter() - t0) * 1000
    try: val = float(open(out).read().strip()); os.unlink(out)
    except Exception: raise SystemExit(f'no result for {case} with {nvim}')
    return wall if case == 'startup' else val
print(f"{'case':<14}{'C med':>10}{'Rust med':>10}{'diff':>8}   {'C min':>9}{'Rust min':>10}{'diff':>8}")
for case in cases:
    a, b = [], []
    for i in range(runs):
        a.append(one(ref, refrt, case)); b.append(one(new, newrt, case))
    ma, mb = statistics.median(a), statistics.median(b)
    print(f"{case:<14}{ma:>10.1f}{mb:>10.1f}{(mb/ma-1)*100:>+7.1f}%   {min(a):>9.1f}{min(b):>10.1f}{(min(b)/min(a)-1)*100:>+7.1f}%", flush=True)
