#ifndef PLAINPAD_CORE_H
#define PLAINPAD_CORE_H

#include <stdbool.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

// Owned byte buffer returned by the Rust core. Release it with pp_free()
// using the same len it carries.
typedef struct {
    unsigned char *ptr;
    size_t len;
    bool ok;
} PpBuffer;

// Absolute path of the autosaved note, or ok == false when HOME is unset.
PpBuffer pp_default_note_path(void);

// Reads a file into a new buffer. ok == false when the file cannot be read.
PpBuffer pp_load_note(const unsigned char *path_ptr, size_t path_len);

// Writes text to path, creating parent directories. Returns false on failure.
bool pp_save_note(const unsigned char *path_ptr,
                  size_t path_len,
                  const unsigned char *text_ptr,
                  size_t text_len);

// Truncates the default note to an empty file. Returns false on failure.
bool pp_reset_default_note(void);

// Frees a buffer previously returned by pp_default_note_path or pp_load_note.
void pp_free(unsigned char *ptr, size_t len);

#ifdef __cplusplus
}
#endif

#endif
