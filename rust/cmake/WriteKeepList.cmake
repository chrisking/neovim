# Write a linker response file with -Wl,--undefined=<fn> for every function
# declared in the cbindgen headers, so the linker keeps them all.
# Usage: cmake -DOUT=<file> -DHEADERS=<h1;h2;...> -P WriteKeepList.cmake
set(lines "")
foreach(h ${HEADERS})
  file(STRINGS "${h}" decls REGEX "^[A-Za-z_][A-Za-z0-9_ *]*[ *]([A-Za-z_][A-Za-z0-9_]*)\\(.*\\);$")
  foreach(d ${decls})
    string(REGEX REPLACE "^[A-Za-z_][A-Za-z0-9_ *]*[ *]([A-Za-z_][A-Za-z0-9_]*)\\(.*" "\\1" fn "${d}")
    string(APPEND lines "-Wl,--undefined=${fn}\n")
  endforeach()
endforeach()
file(WRITE "${OUT}.tmp" "${lines}")
file(COPY_FILE "${OUT}.tmp" "${OUT}" ONLY_IF_DIFFERENT)
