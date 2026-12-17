" hashtab: keys() and for-loops walk a dict in hash slot order, so the order
" pins the hash function, the probe sequence and every grow/shrink step.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
for n in [0, 1, 9, 10, 11, 14, 15, 16, 42, 43, 44, 100, 1000, 1001, 3000]
  let g:d = {}
  for i in range(n)
    let g:d['k' .. i] = i
  endfor
  call Rec('join(keys(g:d), ",")')
endfor
" Removals leave HI_KEY_REMOVED slots; re-adds reuse them; shrinking rehashes.
let g:d = {}
for i in range(200)
  let g:d['x' .. i] = i
endfor
for i in range(0, 199, 3)
  call remove(g:d, 'x' .. i)
endfor
call Rec('join(keys(g:d), ",")')
for i in range(0, 199, 6)
  let g:d['x' .. i] = -i
endfor
call Rec('join(keys(g:d), ",")')
for i in range(200)
  if has_key(g:d, 'x' .. i)
    call remove(g:d, 'x' .. i)
  endif
  if i % 37 == 0
    call Rec('join(keys(g:d), ",")')
  endif
endfor
" Keys with high bytes, empty-ish keys, long keys, colliding prefixes.
let g:d = {}
for k in ['', 'a', 'aa', 'é', 'ü', '日本', repeat('z', 500), "\t", ' ', 'a b', 'A']
  let g:d[k] = 1
endfor
call Rec('string(keys(g:d))')
" Dict functions that build tables internally.
call Rec('string(keys(extend(#{a: 1, b: 2}, #{c: 3, a: 4})))')
call Rec('string(keys(filter(map(range(60), {_, v -> v}), "v:val % 2")->reduce({acc, v -> extend(acc, {string(v): v})}, {})))')
call Rec('string(keys(deepcopy(json_decode(json_encode(map(range(70), "{\"q\" .. v:val: v:val}")->reduce({a, v -> extend(a, v)}, {}))))))')
" A dict changed while being iterated (hash_lock in for-loops).
let g:d = #{a: 1, b: 2, c: 3, d: 4, e: 5}
let g:seen = []
for [k, v] in items(g:d)
  call add(g:seen, k)
  call remove(g:d, k)
endfor
call Rec('string(g:seen) .. string(g:d)')
call RecCmd('let g:')
call Rec('len(getcompletion("", "function")) > 100')
