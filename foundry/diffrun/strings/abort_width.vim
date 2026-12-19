" strings: a `*` width of INT_MIN gives min_field_width (size_t)-INT_MIN; the
" second such field overflows str_l and trips the `pn <= SIZE_MAX - str_l`
" assert (assert! in Rust, plan Q6): both builds end in SIGABRT.
call writefile(['before'], $DIFFRUN_OUT, 'a')
call printf('%*d%*d', -2147483648, 1, -2147483648, 1)
call writefile(['after'], $DIFFRUN_OUT, 'a')
