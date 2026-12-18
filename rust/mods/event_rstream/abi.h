// Frozen copy of build/include/event/rstream.h.generated.h from before the port
// (base 4d9d6aea07). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/event/rstream.h"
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
DLLEXPORT void rstream_init_fd(Loop *loop, RStream *stream, int fd) FUNC_ATTR_NONNULL_ARG(1, 2);
DLLEXPORT void rstream_init_stream(RStream *stream, uv_stream_t *uvstream) FUNC_ATTR_NONNULL_ARG(1, 2);
DLLEXPORT void rstream_init(RStream *stream) FUNC_ATTR_NONNULL_ARG(1);
DLLEXPORT void rstream_start_inner(RStream *stream) FUNC_ATTR_NONNULL_ARG(1);
DLLEXPORT void rstream_start(RStream *stream, stream_read_cb cb, void *data) FUNC_ATTR_NONNULL_ARG(1);
DLLEXPORT void rstream_stop_inner(RStream *stream) FUNC_ATTR_NONNULL_ALL;
DLLEXPORT void rstream_stop(RStream *stream) FUNC_ATTR_NONNULL_ALL;
DLLEXPORT size_t rstream_available(RStream *stream);
DLLEXPORT void rstream_consume(RStream *stream, size_t consumed);
DLLEXPORT void rstream_may_close(RStream *stream);
#include "nvim/func_attr.h"
