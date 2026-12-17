// Coverage builds only (foundry/bin/coverage). Upstream event/proc.c calls
// __gcov_flush(), which GCC 11 removed. The old semantics were "write the
// counters, then zero them". __gcov_dump() alone also marks the data as written,
// so libgcov skips the exit-time dump and every count after the first spawn is
// lost. Reset clears that mark.
void __gcov_dump(void);
void __gcov_reset(void);
void __gcov_flush(void);
void __gcov_flush(void)
{
  __gcov_dump();
  __gcov_reset();
}
