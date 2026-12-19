# Timing harness (plan Q7)

Compares a pure-C reference nvim with the hybrid nvim on fixed editing workloads.

    python3 foundry/timing/gen_data.py          # once: writes utf8.txt, ascii.txt here
    foundry/timing/run.py <ref-nvim> <ref-runtime> <new-nvim> <new-runtime> 7 \
        startup redraw_nowrap redraw_wrap subst_all subst_ic matchfuzzy wmotion cword \
        caseconv gU strfuncs sort maps api_only json_enc json_dec messages

- Each case runs N times, alternating between the two builds, under a 50x200 pty (startup
  runs headless), and the script prints the median and the minimum.
- The cases are in `bench.vim`. Each one records its own elapsed time with `reltime()`.
- Run it on a quiet machine. The reference can be any `build-ref/<sha>` that
  `foundry/bin/diffrun` built, with `runtime/` from the matching `../neovim-ref-<sha>`
  worktree.
