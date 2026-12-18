" base64: vim.base64.encode/decode on every length 0..70 of a fixed byte string,
" all 256 single bytes, and invalid inputs (bad length, letters, padding bits).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
lua << LUA
  local out = {}
  local function rec(s) out[#out + 1] = s end
  local function try(f, x)
    local ok, r = pcall(f, x)
    return ok and ('ok ' .. vim.inspect(r)) or ('ERR ' .. tostring(r):gsub('^.-: ', ''))
  end
  local bytes = {}
  for i = 0, 69 do bytes[#bytes + 1] = string.char((i * 37 + 11) % 256) end
  local s = table.concat(bytes)
  for n = 0, #s do
    local e = vim.base64.encode(s:sub(1, n))
    rec(n .. ' ' .. e .. ' ' .. tostring(vim.base64.decode(e) == s:sub(1, n)))
  end
  for b = 0, 255 do rec('byte ' .. b .. ' ' .. vim.base64.encode(string.char(b))) end
  for _, bad in ipairs({ '', '=', '==', '===', '====', 'Zg', 'Zg=', 'Zg==', 'Zh==', 'Zm9=',
      'Zm8=', 'Z===', 'Zg=a', 'Zm-v', 'Zm9v====', 'Zm9v\0\0\0\0', 'YQ==YQ==', ' Zm9v', 'Zm9v\n' }) do
    rec(vim.inspect(bad) .. ' -> ' .. try(vim.base64.decode, bad))
  end
  rec('nil -> ' .. try(vim.base64.encode, nil))
  rec('num -> ' .. try(vim.base64.encode, 42))
  vim.fn.writefile(out, vim.env.DIFFRUN_OUT, 'a')
LUA
