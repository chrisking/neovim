" event/multiqueue: the order in which queued events run (vim.schedule, timers,
" job callbacks, RPC notifications to self), and events put while processing.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
lua << LUA
  local log = {}
  local function rec(s) log[#log + 1] = s end
  for i = 1, 20 do
    vim.schedule(function()
      rec('sched ' .. i)
      if i % 5 == 0 then vim.schedule(function() rec('nested ' .. i) end) end
    end)
  end
  vim.wait(200, function() return #log >= 24 end)
  for i = 1, 5 do vim.fn.timer_start(0, function() rec('timer ' .. i) end) end
  vim.wait(500, function() return #log >= 29 end)
  local out = {}
  local job = vim.fn.jobstart({ 'sh', '-c', 'for i in 1 2 3 4 5; do echo line$i; done' }, {
    on_stdout = function(_, data) for _, l in ipairs(data) do if l ~= '' then out[#out + 1] = l end end end,
    on_exit = function(_, code) rec('exit ' .. code) end,
  })
  vim.fn.jobwait({ job }, 5000)
  vim.wait(500, function() return log[#log] and log[#log]:match('^exit') end)
  rec('stdout ' .. table.concat(out, ','))
  local chan = vim.fn.sockconnect('pipe', vim.v.servername, { rpc = true })
  for i = 1, 10 do vim.rpcnotify(chan, 'nvim_exec_lua', 'vim.g.n = (vim.g.n or 0) + 1; return 0', {}) end
  vim.wait(2000, function() return vim.g.n == 10 end)
  rec('rpc notifications ' .. tostring(vim.g.n))
  rec('rpcrequest ' .. vim.rpcrequest(chan, 'nvim_eval', '1+1'))
  vim.fn.chanclose(chan)
  vim.fn.writefile(log, vim.env.DIFFRUN_OUT, 'a')
LUA
