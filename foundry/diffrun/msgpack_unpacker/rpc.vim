" msgpack_rpc/unpacker: raw bytes into a server socket: requests,
" notifications, responses to nothing, ext handles, nesting, byte-at-a-time
" delivery, and malformed headers (each on a fresh connection).
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:addr = serverstart('Xunpack.sock')
function! Hex(s) abort
  return join(map(range(len(a:s)), 'printf("%02x", char2nr(a:s[v:val], 1) % 256)'), '')
endfunction
function! Unhex(h) abort
  return list2blob(map(range(0, len(a:h) - 1, 2), 'str2nr(a:h[v:val : v:val + 1], 16)'))
endfunction
" fixstr
function! S(s) abort
  return printf('%02x', 0xa0 + len(a:s)) .. Hex(a:s)
endfunction
" Send hex bytes (optionally one byte per chansend) and return what comes back.
function! Talk(hex, ...) abort
  let s:got = []
  let ch = sockconnect('pipe', g:addr, {'on_data': {c, d, e -> add(s:got, d)}})
  let b = Unhex(a:hex)
  if a:0 && a:1
    for i in range(len(b))
      call chansend(ch, b[i : i])
      sleep 1m
    endfor
  else
    call chansend(ch, b)
  endif
  call wait(300, {-> 0})
  silent! call chanclose(ch)
  let out = []
  for d in s:got
    call add(out, join(d, "\n"))
  endfor
  return Hex(join(out, ''))
endfunction
" [0, 1, "nvim_eval", ["1+2"]]
let g:req = '940001a96e76696d5f6576616c91a3312b32'
call Rec('Talk(g:req)')
call Rec('Talk(g:req, 1)')
" two requests back to back, then a notification
call Rec('Talk(g:req .. "940002" .. S("nvim_eval") .. "91" .. S("4+5") .. "9302" .. S("nvim_set_var") .. "92" .. S("xxx") .. "05")')
call Rec('g:xxx')
" nvim_get_current_buf (ext result) and nvim_buf_get_name with an ext arg
call Rec('Talk("940003" .. S("nvim_get_current_buf") .. "90")')
call Rec('Talk("940004" .. S("nvim_buf_get_name") .. "91d40001")')
call Rec('Talk("940004" .. S("nvim_buf_get_name") .. "91c7010001")')
call Rec('Talk("940004" .. S("nvim_buf_get_name") .. "91c702000101")')
" deep nesting and a map argument
call Rec('Talk("940005a96e76696d5f6576616c91" .. repeat("91", 20) .. "c0")')
call Rec('Talk("940006" .. S("nvim_get_api_info") .. "90")->len() > 1000')
" a dict argument with str and bin keys
call Rec('Talk("94000b" .. S("nvim_eval") .. "91" .. S("1") .. "940020" .. S("nvim_call_function") .. "92" .. S("string") .. "9182" .. S("a") .. "01c40162c3")')
" unknown method, method name too long, wrong arity
call Rec('Talk("940007a3666f6f90")')
call Rec('Talk("940008d965" .. repeat("61", 101) .. "90")')
call Rec('Talk("92000190")')
" response to a request nobody sent; type 5; non-array
call Rec('Talk("9401070102")')
call Rec('Talk("94050101a0")')
call Rec('Talk("c3")')
call Rec('Talk("ff")')
" truncated message, then nothing more
call Rec('Talk("940009a96e76696d5f6576")')
call Rec('Talk("94000aa96e76696d5f6576616c91a3312b32", 1)')
call serverstop(g:addr)
