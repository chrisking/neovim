" map, map_glyph_cache: the hash maps and sets behind Vimscript/API features.
" Each block drives one key/value instantiation hard enough to grow (rehash),
" delete (swap-with-last, tombstones, tombstone-only rehash) and re-insert,
" and records what the user can see: lookups, and iteration order where a
" feature walks keys[] (map_foreach) directly.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'

" --- Map(String, int): namespace ids. nvim_get_namespaces() walks keys[].
for g:i in range(300)
  call nvim_create_namespace('ns' .. (g:i * 7919 % 1000))
endfor
call nvim_create_namespace('')
call nvim_create_namespace("with\nnewline")
call nvim_create_namespace('ns0')
call Rec('items(nvim_get_namespaces())')
call Rec('nvim_create_namespace("ns7")')

" --- Map(int, ptr_t): buffer handles. Many buffers, wipe some, re-create.
let g:bufs = []
for g:i in range(400)
  call add(g:bufs, nvim_create_buf(v:false, v:true))
endfor
for g:b in g:bufs
  if g:b % 3 == 0 || g:b % 7 == 1
    execute 'bwipe!' g:b
  endif
endfor
for g:i in range(150)
  call add(g:bufs, nvim_create_buf(v:true, v:false))
endfor
call Rec('map(copy(g:bufs), {_, b -> nvim_buf_is_valid(b)})')
call Rec('nvim_list_bufs()')
call Rec('bufexists(5) .. bufexists(6) .. bufexists(9999)')

" --- Extmarks (marktree id maps, Map(uint64_t, ...)): set many, delete in
" an interleaved order, set again, read back by id and by range.
new
call setline(1, map(range(200), {i -> repeat('x', i % 40 + 1)}))
let g:ns = nvim_create_namespace('marks')
let g:ids = []
for g:i in range(3000)
  call add(g:ids, nvim_buf_set_extmark(0, g:ns, g:i % 200, g:i % 30 % (g:i % 200 % 40 + 1), {}))
endfor
for g:i in range(0, 2999, 2)
  call nvim_buf_del_extmark(0, g:ns, g:ids[g:i])
endfor
for g:i in range(1, 2999, 6)
  call nvim_buf_del_extmark(0, g:ns, g:ids[g:i])
endfor
for g:i in range(500)
  call nvim_buf_set_extmark(0, g:ns, g:i % 150, 0, {'id': 100000 + g:i * 13})
endfor
call Rec('len(nvim_buf_get_extmarks(0, g:ns, 0, -1, {}))')
call Rec('nvim_buf_get_extmarks(0, g:ns, [10, 0], [12, -1], {})')
call Rec('map(range(0, 60, 3), {_, i -> nvim_buf_get_extmark_by_id(0, g:ns, g:ids[i], {})})')
call Rec('nvim_buf_get_extmark_by_id(0, g:ns, 100000 + 499 * 13, {})')
" Edits move marks through the marktree damage map (Map(uint64_t, MTDamagePair)).
1,50delete
call append(20, repeat(['yy'], 30))
call Rec('nvim_buf_get_extmarks(0, g:ns, [0, 0], [3, -1], {})')
call Rec('len(nvim_buf_get_extmarks(0, g:ns, 0, -1, {}))')
bwipe!

" --- Highlights: HlEntry attr cache (Set(HlEntry)) and namespace colors
" (Map(ColorKey, ColorItem), whose missing entries read as -1 ids).
for g:i in range(400)
  call nvim_set_hl(0, 'MapGrp' .. g:i, {'fg': g:i * 40503 % 0x1000000,
        \ 'bg': g:i * 97 % 0x1000000, 'bold': g:i % 2, 'italic': g:i % 3 == 0,
        \ 'ctermfg': g:i % 256, 'blend': g:i % 101})
endfor
call Rec('map(range(0, 399, 37), {_, i -> nvim_get_hl(0, {"name": "MapGrp" .. i})})')
call Rec('map(range(0, 399, 41), {_, i -> synIDattr(hlID("MapGrp" .. i), "fg#")})')
let g:hns = []
for g:k in range(20)
  call add(g:hns, nvim_create_namespace('hl' .. g:k))
  for g:i in range(40)
    call nvim_set_hl(g:hns[-1], 'NsGrp' .. g:i, g:i % 5 == 0
          \ ? {'link': 'MapGrp' .. (g:i * g:k % 400)}
          \ : {'fg': g:k * 1000 + g:i, 'underline': (g:i + g:k) % 2, 'default': g:i % 7 == 0})
  endfor
endfor
call Rec('nvim_get_hl(g:hns[3], {})')
call Rec('nvim_get_hl(g:hns[19], {"name": "NsGrp5"})')
call Rec('nvim_get_hl(g:hns[19], {"name": "NsGrp5", "link": v:false})')
call Rec('nvim_get_hl(g:hns[7], {"name": "NoSuchGroup"})')
" Redefine and clear groups, then look again.
for g:i in range(0, 39, 3)
  call nvim_set_hl(g:hns[3], 'NsGrp' .. g:i, {})
endfor
call Rec('nvim_get_hl(g:hns[3], {})')
call nvim_win_set_hl_ns(0, g:hns[5])
call Rec('nvim_get_hl_ns({"winid": 0})')
call Rec('hlexists("NsGrp1") .. hlexists("MapGrp399")')
" Combined/blended attributes go through the HlEntry cache: render text with
" extmark highlights and read back the attributes of the screen cells.
call setline(1, repeat('abcdefghij', 8))
let g:dns = nvim_create_namespace('deco')
for g:i in range(60)
  call nvim_buf_set_extmark(0, g:dns, 0, g:i, {'end_col': g:i + 5,
        \ 'hl_group': 'MapGrp' .. (g:i * 13 % 400), 'hl_mode': 'combine', 'priority': 100 + g:i})
endfor
redraw!
let g:a1 = map(range(1, 70), {_, c -> screenattr(1, c)})
call nvim_buf_clear_namespace(0, g:dns, 0, -1)
redraw!
for g:i in range(60)
  call nvim_buf_set_extmark(0, g:dns, 0, g:i, {'end_col': g:i + 5,
        \ 'hl_group': 'MapGrp' .. (g:i * 13 % 400), 'hl_mode': 'combine', 'priority': 100 + g:i})
endfor
redraw!
let g:a2 = map(range(1, 70), {_, c -> screenattr(1, c)})
call Rec('g:a1 == g:a2')
call Rec('len(uniq(sort(copy(g:a1))))')
call nvim_win_set_hl_ns(0, 0)
%delete _

" --- Glyph cache (Set(glyph)): many distinct clusters longer than 4 bytes are
" drawn, past several rehashes, then read back from the screen.
let g:clusters = []
for g:i in range(200)
  call add(g:clusters, nr2char(0x61 + g:i % 26) .. nr2char(0x300 + g:i % 40)
        \ .. nr2char(0x300 + g:i / 40 + 50))
endfor
call setline(1, [join(g:clusters[:59], ''), join(g:clusters[60:119], ''),
      \ join(g:clusters[120:], ''), join(reverse(copy(g:clusters[:59])), '')])
redraw!
let g:cells = []
for g:r in range(1, 4)
  call add(g:cells, join(map(range(1, 70), {_, c -> screenstring(g:r, c)}), '|'))
endfor
call Rec('g:cells')
call Rec('strdisplaywidth(getline(3))')
%delete _
call setline(1, join(g:clusters[100:], ''))
redraw!
call Rec('join(map(range(1, 40), {_, c -> screenstring(1, c)}), "|")')
%delete _

" --- Set(path_t): v:oldfiles is deduplicated through ShaDa with path keys.
" hash_path_t ignores exactly one trailing separator (path_cmp does too).
let g:sd = tempname()
set shada=!,'100,<50,s10,h
let g:paths = ['/q', '/q/', '/q//', '/qq/', '/qq', '/a/b', '/a/b/', '/a//b', '//', '/',
      \ '/x/y/z/', '/x/y/z', '/é/', '/é', '/a/b//', '/m:/', '/m:']
for g:p in g:paths
  execute 'edit' fnameescape(g:p)
  call setline(1, 'x')
  mark a
  execute 'wshada' fnameescape(g:sd)
  bwipe!
endfor
let v:oldfiles = []
execute 'rshada!' fnameescape(g:sd)
call Rec('v:oldfiles')
call delete(g:sd)

" --- Map(cstr_t, ptr_t) with deletes: signs. sign_getdefined() walks keys[].
for g:i in range(150)
  call sign_define('MapSign' .. (g:i * 37 % 150), {'text': printf('%02d', g:i % 100)})
endfor
for g:i in range(0, 149, 4)
  call sign_undefine('MapSign' .. g:i)
endfor
for g:i in range(0, 149, 8)
  call sign_define('MapSign' .. g:i, {'text': 'R'})
endfor
call Rec('map(sign_getdefined(), {_, d -> d.name .. "=" .. d.text})')
call Rec('[sign_getdefined("MapSign4"), sign_getdefined("MapSign8")[0].text]')

" --- Map(String, int) / Map(int, String) with deletes: augroups.
for g:i in range(120)
  execute 'augroup MapAug' .. (g:i * 53 % 120)
  execute 'autocmd BufEnter *.map' .. g:i .. ' let x = 1'
  augroup END
endfor
for g:i in range(0, 119, 3)
  execute 'autocmd! MapAug' .. g:i
  execute 'augroup! MapAug' .. g:i
endfor
for g:i in range(0, 119, 9)
  call nvim_create_augroup('MapAug' .. g:i, {})
endfor
call Rec('map(range(120), {_, i -> exists("#MapAug" .. i)})')
call Rec('len(nvim_get_autocmds({"event": "BufEnter"}))')
call Rec('map(nvim_get_autocmds({"group": "MapAug7"}), {_, a -> a.pattern})')
call RecCmd('augroup')

" --- Map(cstr_t, ptr_t) in ShaDa history merging (deletes of duplicates).
let g:sd2 = tempname()
for g:i in range(80)
  call histadd(':', 'cmd' .. (g:i % 50))
endfor
execute 'wshada!' fnameescape(g:sd2)
call histdel(':')
for g:i in range(60)
  call histadd(':', 'cmd' .. (g:i * 3 % 70))
endfor
execute 'wshada' fnameescape(g:sd2)
call histdel(':')
execute 'rshada!' fnameescape(g:sd2)
call Rec('map(range(1, histnr(":")), {_, i -> histget(":", i)})')
call delete(g:sd2)
