// Frozen copy of build/include/channel.h.generated.h from before the port
// (base 4bece9db21). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/channel.h"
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
DLLEXPORT void channel_teardown(void);
DLLEXPORT void channel_free_all_mem(void);
DLLEXPORT bool channel_close(uint64_t id, ChannelPart part, const char **error);
DLLEXPORT void channel_init(void);
DLLEXPORT Channel *channel_alloc(ChannelStreamType type) FUNC_ATTR_NONNULL_RET;
DLLEXPORT void channel_create_event(Channel *chan, const char *ext_source);
DLLEXPORT void channel_incref(Channel *chan);
DLLEXPORT void channel_decref(Channel *chan);
DLLEXPORT void callback_reader_free(CallbackReader *reader);
DLLEXPORT void callback_reader_start(CallbackReader *reader, const char *type);
DLLEXPORT Channel *channel_job_start(char **argv, const char *exepath, CallbackReader on_stdout, CallbackReader on_stderr, Callback on_exit, bool pty, bool rpc, bool overlapped, bool detach, ChannelStdinMode stdin_mode, const char *cwd, uint16_t pty_width, uint16_t pty_height, dict_T *env, varnumber_T *status_out);
DLLEXPORT uint64_t channel_connect(bool tcp, const char *address, bool rpc, bool trust, CallbackReader on_output, int timeout, const char **error);
DLLEXPORT void channel_from_connection(SocketWatcher *watcher);
DLLEXPORT uint64_t channel_from_stdio(bool rpc, CallbackReader on_output, const char **error) FUNC_ATTR_NONNULL_ALL;
DLLEXPORT size_t channel_send(uint64_t id, char *data, size_t len, bool data_owned, const char **error) FUNC_ATTR_NONNULL_ALL;
DLLEXPORT size_t on_channel_data(RStream *stream, const char *buf, size_t count, void *data, bool eof);
DLLEXPORT size_t on_job_stderr(RStream *stream, const char *buf, size_t count, void *data, bool eof);
DLLEXPORT void channel_reader_callbacks(Channel *chan, CallbackReader *reader);
DLLEXPORT void channel_terminal_alloc(buf_T *buf, Channel *chan);
DLLEXPORT void channel_event(Channel *chan, event_T event);
DLLEXPORT bool channel_job_running(uint64_t id);
DLLEXPORT Dict channel_info(uint64_t id, Arena *arena);
DLLEXPORT Array channel_all_info(Arena *arena);
#include "nvim/func_attr.h"
