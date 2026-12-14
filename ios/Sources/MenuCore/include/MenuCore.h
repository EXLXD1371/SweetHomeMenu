#pragma once
// The caller owns the returned UTF-8 JSON. All paths come from the native host.
char * _Nonnull shm_call(const char * _Nonnull directory, const char * _Nonnull images,
                         const char * _Nonnull input, const char * _Nonnull file);
void shm_free(char * _Nonnull response);
