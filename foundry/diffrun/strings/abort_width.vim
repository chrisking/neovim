" strings: negative `*` widths. Before #35 a width of INT_MIN gave
" min_field_width (size_t)-INT_MIN and the second such field tripped the
" `pn <= SIZE_MAX - str_l` assert (SIGABRT). Since #35 negative widths get the
" same 1 MiB limit as positive ones (E1510), so the session now runs to the end.
execute 'source' expand('<sfile>:p:h:h') .. '/lib.vim'
for s:f in ["printf('%*d%*d', -2147483648, 1, -2147483648, 1)",
      \ "printf('%*d', -2147483648, 1)", "printf('%*d', -1048577, 1)",
      \ "printf('%1$*2$d', 1, -2000000)", "strlen(printf('%*d', -1048576, 1))",
      \ "printf('%*d|', -3, 1)", "printf('%-*d|', -3, 1)", "printf('%*s|', -2, 'ab')"]
  call Rec(s:f)
endfor
