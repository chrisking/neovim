-- A terminal whose job was stopped no longer blocks :wqall (channel.c
-- channel_job_running: false as soon as the job is stopped).
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each
local clear, command = n.clear, n.command

describe(':wqall with a terminal', function()
  before_each(function()
    t.skip(t.is_os('win'), 'POSIX sleep')
    clear()
  end)

  it('exits once the job has been stopped', function()
    command('terminal sleep 100')
    command('call jobstop(&channel)')
    n.expect_exit(command, 'wqall')
  end)
end)
