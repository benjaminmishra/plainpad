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

// Opaque handle to the shared document model (tabs, selection, storage).
typedef struct PpWorkspace PpWorkspace;

PpWorkspace *pp_workspace_create(void);
void pp_workspace_free(PpWorkspace *workspace);

// JSON snapshot of the UI state:
// {
//   "tabs": [{"id": 1, "title": "note.txt", "dirty": false, "path": "/..." | null}],
//   "selected": 0,
//   "text": "selected tab text",
//   "error": "message" | null,
//   "can_add_tab": true,
//   "max_tabs": 10
// }
PpBuffer pp_workspace_state(const PpWorkspace *workspace);

bool pp_workspace_new_tab(PpWorkspace *workspace);
bool pp_workspace_open(PpWorkspace *workspace, const unsigned char *path_ptr, size_t path_len);
void pp_workspace_close(PpWorkspace *workspace, size_t index);
void pp_workspace_select(PpWorkspace *workspace, size_t index);
void pp_workspace_select_number(PpWorkspace *workspace, size_t number);
void pp_workspace_select_next(PpWorkspace *workspace);
void pp_workspace_select_previous(PpWorkspace *workspace);
bool pp_workspace_edit_selected(PpWorkspace *workspace, const unsigned char *text_ptr, size_t text_len);
bool pp_workspace_save_selected(PpWorkspace *workspace);
bool pp_workspace_save_selected_as(PpWorkspace *workspace, const unsigned char *path_ptr, size_t path_len);
void pp_workspace_clear_error(PpWorkspace *workspace);

// Frees a buffer previously returned through PpBuffer.
void pp_free(unsigned char *ptr, size_t len);

#ifdef __cplusplus
}
#endif

#endif
