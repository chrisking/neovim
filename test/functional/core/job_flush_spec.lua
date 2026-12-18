-- Output of a job whose grandchild keeps stdout/stderr open still reaches a
-- buffered callback after the job exits (event/proc.c flush_stream).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local eq, clear, exec, eval, fn = t.eq, n.clear, n.exec, n.eval, n.fn

describe('job output after exit with a lingering grandchild', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX sh')
    clear()
  end)

  it('stdout_buffered gets the output and EOF', function()
    exec([[
      let g:j = jobstart(['sh', '-c', '(sleep 3) & echo hi'], {
            \ 'stdout_buffered': v:true,
            \ 'on_stdout': {j, d, e -> extend(g:, {'out': d})}})
    ]])
    fn.jobwait({ eval('g:j') }, 2000)
    t.retry(nil, 1000, function()
      eq({ 'hi', '' }, eval('get(g:, "out", v:null)'))
    end)
  end)

  it('stderr_buffered gets the output and EOF', function()
    exec([[
      let g:j = jobstart(['sh', '-c', '(sleep 3) & echo hi >&2'], {
            \ 'stderr_buffered': v:true,
            \ 'on_stderr': {j, d, e -> extend(g:, {'err': d})}})
    ]])
    fn.jobwait({ eval('g:j') }, 2000)
    t.retry(nil, 1000, function()
      eq({ 'hi', '' }, eval('get(g:, "err", v:null)'))
    end)
  end)
end)
