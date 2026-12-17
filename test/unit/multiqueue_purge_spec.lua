local t = require('test.unit.testutil')
local describe = t.describe
local itp = t.gen_itp(t.it)

local cimport = t.cimport
local ffi = t.ffi
local eq = t.eq

local multiqueue = cimport('./test/unit/fixtures/multiqueue.h')

describe('multiqueue_purge_events', function()
  local parent, child1, child2

  local function put(q, str)
    multiqueue.ut_multiqueue_put(q, str)
  end

  local function get(q)
    return ffi.string(multiqueue.ut_multiqueue_get(q))
  end

  local function sizes()
    return {
      tonumber(multiqueue.multiqueue_size(child1)),
      tonumber(multiqueue.multiqueue_size(child2)),
      tonumber(multiqueue.multiqueue_size(parent)),
    }
  end

  local function setup()
    parent = multiqueue.multiqueue_new(ffi.NULL, ffi.NULL)
    child1 = multiqueue.multiqueue_new_child(parent)
    child2 = multiqueue.multiqueue_new_child(parent)
    put(child1, 'c1i1')
    put(child2, 'c2i1')
    put(child1, 'c1i2')
    put(child2, 'c2i2')
    put(child1, 'c1i3')
  end

  itp('empties a child queue and drops its events from the parent', function()
    setup()
    multiqueue.multiqueue_purge_events(child2)
    eq(true, multiqueue.multiqueue_empty(child2))
    eq({ 3, 0, 3 }, sizes())
    eq('c1i1', get(parent))
    eq('c1i2', get(parent))
    eq('c1i3', get(parent))
    eq(true, multiqueue.multiqueue_empty(parent))
  end)

  itp('empties the parent and every child', function()
    setup()
    multiqueue.multiqueue_purge_events(parent)
    eq({ 0, 0, 0 }, sizes())
    eq(true, multiqueue.multiqueue_empty(parent))
    eq(true, multiqueue.multiqueue_empty(child1))
    eq(true, multiqueue.multiqueue_empty(child2))
  end)

  itp('leaves a queue usable after a purge', function()
    setup()
    multiqueue.multiqueue_purge_events(child1)
    put(child1, 'c1i4')
    eq({ 1, 2, 3 }, sizes())
    eq('c2i1', get(parent))
    eq('c2i2', get(parent))
    eq('c1i4', get(parent))
  end)

  itp('does nothing to an empty queue', function()
    setup()
    local q = multiqueue.multiqueue_new_child(parent)
    multiqueue.multiqueue_purge_events(q)
    eq(true, multiqueue.multiqueue_empty(q))
    eq({ 3, 2, 5 }, sizes())
  end)
end)
