-- How rpcrequest() reports an error response from the peer (msgpack_rpc/channel.c).
-- A [type, message] error is used as-is only when the type is a known error type;
-- anything else is reported as "unknown error".
local t = require('test.testutil')
local n = require('test.functional.testnvim')()
local describe, it, before_each = t.describe, t.it, t.before_each

local clear, eval, api = n.clear, n.eval, n.api
local eq, run = t.eq, n.run

describe('rpcrequest() error response', function()
  local cid
  before_each(function()
    clear()
    cid = api.nvim_get_chan_info(0).id
  end)

  --- The error rpcrequest() raises when the peer replies with `response` as the error.
  --- (n.run() re-raises an error from the setup callback after stopping the loop.)
  local function err_for(response)
    return t.pcall_err(
      run,
      function()
        n.set_method_error(response)
      end,
      nil,
      function()
        eval(('rpcrequest(%d, "f")'):format(cid))
      end
    )
  end

  it('uses a [type, message] error with a known type', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nboom', err_for({ 0, 'boom' }))
  end)

  it('reports a [type, message] error with an unknown type as unknown', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nunknown error', err_for({ 99, 'boom' }))
  end)

  it('reports a [type, message] error with a non-integer type as unknown', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nunknown error', err_for({ 'x', 'boom' }))
  end)

  it('reports an error that is a string as that string', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nplain', err_for('plain'))
  end)

  it('uses a [type, message] error with type Validation', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nboom', err_for({ 1, 'boom' }))
  end)

  it('reports a [type, message] error with an integer type that is not an API error', function()
    eq("Vim:Invoking 'f' on channel " .. cid .. ':\nunknown error', err_for({ 5, 'boom' }))
  end)
end)
