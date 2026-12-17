" math: xfpclassify/xisinf/xisnan through user-visible float paths.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
let g:vals = ['1.0/0', '-1.0/0', '0.0/0', '-(0.0/0)', '0.0', '-0.0', '1.0e-310', '1.7976931348623157e308', '2.5']
for v in g:vals
  call Rec('isinf(' .. v .. ')')
  call Rec('isnan(' .. v .. ')')
  call Rec('string(' .. v .. ')')
  call Rec('json_encode(' .. v .. ')')
  call Rec('msgpackdump([' .. v .. '])')
  call Rec('printf("%f|%e|%g|%5.2f", ' .. v .. ', ' .. v .. ', ' .. v .. ', ' .. v .. ')')
  call Rec('luaeval("vim.json.encode(_A)", ' .. v .. ')')
endfor
call Rec('isinf("x")')
call Rec('isnan(1)')
