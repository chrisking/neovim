// Frozen copy of build/include/os/input.h.generated.h from before the port
// (base 8e655a173d). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/os/input.h"
#define DEFINE_FUNC_ATTRIBUTES
#include "nvim/func_attr.h"
#undef DEFINE_FUNC_ATTRIBUTES
#ifndef DLLEXPORT
#  ifdef MSWIN
#    define DLLEXPORT __declspec(dllexport)
#  else
#    define DLLEXPORT
#  endif
#endif
DLLEXPORT int input_get(uint8_t *buf, int maxlen, int ms, int tb_change_cnt, MultiQueue *events);
DLLEXPORT bool os_char_avail(void);
DLLEXPORT void os_breakcheck(void);
DLLEXPORT void line_breakcheck(void);
DLLEXPORT void fast_breakcheck(void);
DLLEXPORT bool os_isatty(int fd);
DLLEXPORT size_t input_available(void);
DLLEXPORT void input_enqueue_raw(const char *data, size_t size);
DLLEXPORT size_t input_enqueue(uint64_t chan_id, String keys);
DLLEXPORT void input_enqueue_mouse(int code, uint8_t modifier, int grid, int row, int col);
DLLEXPORT bool input_blocking(void);
DLLEXPORT bool input_waiting(void);
DLLEXPORT bool os_input_ready(MultiQueue *events);
#include "nvim/func_attr.h"
