#pragma once

#include <uv.h>

#include "nvim/event/defs.h"

typedef struct {
  Proc proc;
  uv_process_t uv;
  uv_process_options_t uvopts;
  uv_stdio_container_t uvstdio[4];
} LibuvProc;

#include "event/libuv_proc.rs.h"  // event/libuv_proc.c is fully ported: rust/mods/event_libuv_proc
