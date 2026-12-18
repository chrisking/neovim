// Frozen copy of build/include/event/stream.h.generated.h from before the port
// (base 4dbe000f14). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/event/stream.h"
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
DLLEXPORT int stream_set_blocking(int fd, bool blocking);
DLLEXPORT void stream_init(Loop *loop, Stream *stream, int fd, uv_stream_t *uvstream) FUNC_ATTR_NONNULL_ARG(2);
DLLEXPORT void stream_may_close(Stream *stream) FUNC_ATTR_NONNULL_ARG(1);
DLLEXPORT void stream_close_handle(Stream *stream) FUNC_ATTR_NONNULL_ALL;
#include "nvim/func_attr.h"
