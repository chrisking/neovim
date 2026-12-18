" msgpack_rpc/packer: msgpackdump() of every value kind at the size boundaries,
" nested containers, and large values that force buffer flushes. ext8 values
" with 0 or 3..255 payload bytes are left out on purpose: the reference
" predates the #23 fix (foundry/DIVERGENCE.md); the oracle spec pins them.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
function! D(v) abort
  return string(msgpackdump([a:v], 'B'))
endfunction
for s:n in [0, 1, 127, 128, 255, 256, 65535, 65536, 0xfffffff, 0x10000000, 0xffffffff, 0x100000000, v:numbermax, -1, -32, -33, -128, -129, -32768, -32769, -2147483648, -2147483649, v:numbermin]
  call Rec('D(' .. s:n .. ')')
endfor
for s:f in [0.0, -0.0, 1.5, 1.0e308, -2.5e-300]
  call Rec('D(' .. string(s:f) .. ')')
endfor
call Rec('D(v:true) .. D(v:false) .. D(v:null)')
for s:len in [0, 31, 32, 254, 255, 256, 65534, 65535, 65536, 100000]
  call Rec('sha256(D(repeat("a", ' .. s:len .. ')))')
  call Rec('sha256(D({"_TYPE": v:msgpack_types.string, "_VAL": [repeat("b", ' .. s:len .. ')]}))')
endfor
for s:len in [1, 2, 256, 65534, 65535, 70000]
  call Rec('sha256(D({"_TYPE": v:msgpack_types.ext, "_VAL": [7, [repeat("e", ' .. s:len .. ')]]}))')
endfor
call Rec('D([])')
call Rec('D([1])')
call Rec('D([[[[1]]]])')
call Rec('D({})')
call Rec('sha256(D(range(20)))')
call Rec('sha256(D(range(70000)))')
call Rec('sha256(D(map(range(300), {i -> {"k" .. i: [i, string(i), {"n": [i]}]}})))')
call Rec('sha256(D({"_TYPE": v:msgpack_types.map, "_VAL": map(range(40), {i -> [i, [i, i]]})}))')
call Rec('sha256(join(map(range(500), {i -> D(repeat([i], i % 20))}), ""))')
call Rec('msgpackparse(msgpackdump([{"a": [1, 2.5, "x", v:true]}])) ==# [{"a": [1, 2.5, "x", v:true]}]')
call Rec('json_encode(nvim_get_api_info()[1].version)')
