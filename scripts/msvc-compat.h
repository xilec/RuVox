#ifndef RUVOX_MSVC_COMPAT_H
#define RUVOX_MSVC_COMPAT_H

/* espeak-rs-sys vendors espeak-ng headers that call __has_include_next
 * unconditionally (compat/unistd.h, compat/endian.h, compat/getopt.h).
 * MSVC has no such macro: with Visual Studio 18 the C build fails with
 * C7780/C1017. MSVC /D cannot define function-like macros, so the Windows
 * jobs force-include this header with /FI and define the probe as 0 — the
 * GNU compatibility shims then skip #include_next, which is what Windows
 * needs. Clang/older compilers that provide the macro keep their behaviour. */
#ifndef __has_include_next
#define __has_include_next(x) 0
#endif

#endif
