" event/loop: polling with and without timeouts, events from other threads
" (uv async -> thread_events -> fast_events), deferred events, nested polls.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
lua <<EOF
_G.res = {}
-- vim.wait: loop_poll_events with timeouts; callback reached / not reached
table.insert(res, tostring(vim.wait(50, function() return false end, 10)))
local done = false
vim.defer_fn(function() done = true end, 20)
table.insert(res, tostring(vim.wait(5000, function() return done end, 5)))
-- an async handle signalled from a worker thread (loop_schedule_fast path in luv)
local got = {}
local async
async = vim.uv.new_async(function(v) table.insert(got, v); async:close() end)
local t = vim.uv.new_thread(function(a) a:send('from-thread') end, async)
t:join()
vim.wait(5000, function() return #got > 0 end)
table.insert(res, table.concat(got, ','))
-- work queue: after_work runs on the main loop
local w = {}
local work = vim.uv.new_work(function(n) return n * 2 end, function(r) table.insert(w, r) end)
for i = 1, 5 do work:queue(i) end
vim.wait(5000, function() return #w == 5 end)
table.sort(w)
table.insert(res, table.concat(w, ','))
-- vim.schedule from inside a fast callback, then nested vim.wait
local order = {}
local tm = vim.uv.new_timer()
tm:start(1, 0, function()
  table.insert(order, 'fast')
  vim.schedule(function() table.insert(order, 'scheduled') end)
  tm:close()
end)
vim.wait(5000, function() return #order == 2 end)
table.insert(res, table.concat(order, ','))
EOF
call Rec('luaeval("_G.res")')
call Rec('jobwait([jobstart(["sh", "-c", "exit 0"])], 5000)')
