// C interface to diomedes (implemented in de/crates/host). Keep in sync with src/lib.rs.
#ifndef DIOMEDES_H
#define DIOMEDES_H
#include <stdint.h>
#include <stddef.h>

typedef struct DiomedesHost DiomedesHost;

// apps_dir: folder of DiomedesOS .app bundles. pins: newline-separated external .app paths.
DiomedesHost *diomedes_create(uint32_t w, uint32_t h, const char *apps_dir, const char *home, const char *pins);
void diomedes_destroy(DiomedesHost *);
void diomedes_resize(DiomedesHost *, uint32_t w, uint32_t h);
void diomedes_set_clock(DiomedesHost *, const char *text);
// kind: 0 move, 1 down, 2 up. Returns a dock index to launch externally, or -1.
int32_t diomedes_pointer(DiomedesHost *, int32_t kind, int32_t x, int32_t y);
void diomedes_char(DiomedesHost *, uint32_t codepoint);
// key: 0 backspace, 1 enter, 2 left, 3 right, 4 up, 5 down, 6 escape, 7 tab
void diomedes_key(DiomedesHost *, int32_t key);
int32_t diomedes_open(DiomedesHost *, const char *id, int32_t x, int32_t y);
// out must hold exactly width*height*4 bytes (RGBA). Returns 0, or -1 on size mismatch.
int32_t diomedes_render(DiomedesHost *, uint8_t *out, size_t len);
int32_t diomedes_bundle_count(DiomedesHost *);
int32_t diomedes_bundle_info(DiomedesHost *, int32_t index, char *path, size_t cap, int32_t *external);
// rgba: w*h premultiplied RGBA.
void diomedes_set_icon(DiomedesHost *, int32_t index, const uint8_t *rgba, uint32_t w, uint32_t h);
// Scroll at (x, y); positive lines scroll towards later content.
void diomedes_scroll(DiomedesHost *, int32_t x, int32_t y, int32_t lines);
// 0 copy, 1 cut, 2 paste, 3 select all, 4 save, 5 close window, 6 next window,
// 7 previous window, 8 AppGrid, 9 screenshot
void diomedes_shortcut(DiomedesHost *, int32_t code);
/* mods: 1 Cmd/Ctrl, 2 Option/Alt, 4 Shift. Returns like diomedes_pointer; -2 shut down, -3 restart, -4 log out. */
int32_t diomedes_combo(DiomedesHost *, uint8_t mods, uint32_t codepoint);
void diomedes_clipboard_set(const char *text);
int32_t diomedes_clipboard_get(char *buf, size_t cap);
size_t diomedes_screenshot_len(DiomedesHost *);
size_t diomedes_screenshot_read(DiomedesHost *, uint8_t *out, size_t cap);
// out: x, y, w, h. index -1 is the AppGrid button.
int32_t diomedes_dock_rect(DiomedesHost *, int32_t index, int32_t *out);
// 1 while a window animation is running (redraw every frame), else 0.
int32_t diomedes_animating(DiomedesHost *);
int32_t diomedes_clock24(void);
void diomedes_set_dark(int32_t dark);
void diomedes_set_wallpaper(const char *name);
// hex like "#ff8800"; returns 0, or -1 if not a colour
int32_t diomedes_set_accent(const char *hex);
#endif
