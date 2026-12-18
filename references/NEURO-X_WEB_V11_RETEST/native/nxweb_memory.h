#ifndef NXWEB_MEMORY_H
#define NXWEB_MEMORY_H
#include <stddef.h>
#include <stdint.h>
/* Kernel supplies SHA-256 verification. No allocation, OS calls or libc. */
typedef int (*nx_verify)(const uint8_t *, size_t, const uint8_t digest[32]);
typedef int (*nx_visit)(const uint8_t *, size_t, const uint8_t *, size_t, void *);
/* Returns record count; -1 invalid data, -2 callback stopped. */
int nxweb_visit(const uint8_t *image, size_t n, nx_verify verify, nx_visit visit, void *context);
#endif
