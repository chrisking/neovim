# diffrun sessions

`foundry/bin/diffrun foundry/diffrun/<module>` runs every `*.vim` here in a pure-C
reference nvim and the hybrid nvim and diffs what each session records.

A session appends result lines to `$DIFFRUN_OUT`:

    call writefile([string(isinf(1.0/0))], $DIFFRUN_OUT, 'a')

Use `call Rec(expr)` after sourcing `../lib.vim` for less typing. After the
script, diffrun adds `:messages`, `v:errmsg` and the exit code. Record values
and errors, never timings, PIDs or paths, which differ between runs.
