// C interface to cultivar (implemented in de/crates/host). Keep in sync with src/lib.rs.
#ifndef CULTIVAR_H
#define CULTIVAR_H
#include <stdint.h>
#include <stddef.h>

typedef struct CultivarHost CultivarHost;

// apps_dir: folder of cultivarOS .app bundles. pins: newline-separated external .app paths.
CultivarHost *cultivar_create(uint32_t w, uint32_t h, const char *apps_dir, const char *home, const char *pins);
void cultivar_destroy(CultivarHost *);
void cultivar_resize(CultivarHost *, uint32_t w, uint32_t h);
void cultivar_set_clock(CultivarHost *, const char *text);
// kind: 0 move, 1 down, 2 up. Returns a dock index to launch externally, or -1.
int32_t cultivar_pointer(CultivarHost *, int32_t kind, int32_t x, int32_t y);
void cultivar_char(CultivarHost *, uint32_t codepoint);
// key: 0 backspace, 1 enter, 2 left, 3 right, 4 up, 5 down, 6 escape, 7 tab
void cultivar_key(CultivarHost *, int32_t key);
int32_t cultivar_open(CultivarHost *, const char *id, int32_t x, int32_t y);
// out must hold exactly width*height*4 bytes (RGBA). Returns 0, or -1 on size mismatch.
int32_t cultivar_render(CultivarHost *, uint8_t *out, size_t len);
int32_t cultivar_bundle_count(CultivarHost *);
int32_t cultivar_bundle_info(CultivarHost *, int32_t index, char *path, size_t cap, int32_t *external);
// rgba: w*h premultiplied RGBA.
void cultivar_set_icon(CultivarHost *, int32_t index, const uint8_t *rgba, uint32_t w, uint32_t h);
// Scroll at (x, y); positive lines scroll towards later content.
void cultivar_scroll(CultivarHost *, int32_t x, int32_t y, int32_t lines);
// 0 copy, 1 cut, 2 paste, 3 select all, 4 save, 5 close window, 6 next window,
// 7 previous window, 8 AppGrid, 9 screenshot
void cultivar_shortcut(CultivarHost *, int32_t code);
void cultivar_clipboard_set(const char *text);
int32_t cultivar_clipboard_get(char *buf, size_t cap);
size_t cultivar_screenshot_len(CultivarHost *);
size_t cultivar_screenshot_read(CultivarHost *, uint8_t *out, size_t cap);
// out: x, y, w, h. index -1 is the AppGrid button.
int32_t cultivar_dock_rect(CultivarHost *, int32_t index, int32_t *out);
// 1 while a window animation is running (redraw every frame), else 0.
int32_t cultivar_animating(CultivarHost *);
int32_t cultivar_clock24(void);
void cultivar_set_dark(int32_t dark);
void cultivar_set_wallpaper(const char *name);
// hex like "#ff8800"; returns 0, or -1 if not a colour
int32_t cultivar_set_accent(const char *hex);
#endif
