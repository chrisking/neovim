-- Jobs that already exited, but whose stdin write is still pending, at the time
-- nvim exits (event/proc.c proc_stop and proc_close during teardown).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each, after_each = t.describe, t.it, t.before_each, t.after_each
local eq, clear, fn = t.eq, n.clear, n.fn

--- Runs a child nvim with `script` (Vimscript lines); returns its exit code.
local function run_child(script)
  t.write_file('Xteardown.vim', table.concat(script, '\n') .. '\n')
  fn.system({
    n.nvim_prog,
    '--clean',
    '--headless',
    '-u',
    'NONE',
    '-i',
    'NONE',
    '-S',
    'Xteardown.vim',
  })
  return n.eval('v:shell_error')
end

describe('job teardown at exit', function()
  before_each(function()
    t.skip(not t.is_os('linux'), 'POSIX sh, pipe buffer behaviour')
    clear()
  end)
  after_each(function()
    os.remove('Xteardown.vim')
    os.remove('Xmarker')
  end)

  -- `sh` exits at once, but a subshell keeps its stdin (fd 3) open, so a big
  -- write stays pending and the job stays registered.
  it('does not signal the process group of a job that exited normally', function()
    eq(
      0,
      run_child({
        [[let j = jobstart(['sh', '-c', 'exec 3<&0; (sleep 1; echo done > Xmarker) & exit 0'])]],
        [[call chansend(j, repeat('x', 200000))]],
        'sleep 300m',
        'qa!',
      })
    )
    eq('done\n', t.read_file('Xmarker'))
  end)

  it('closes a detached job that already exited only once', function()
    eq(
      0,
      run_child({
        [[let j = jobstart(['sh', '-c', 'exec 3<&0; (sleep 1) & exit 0'], {'detach': v:true})]],
        [[call chansend(j, repeat('x', 200000))]],
        'sleep 300m',
        'qa!',
      })
    )
  end)
end)
