// C interface of the Rust core (crates/ecam-linux/src/ffi.rs). Keep in sync.
#pragma once

#include <cstddef>
#include <cstdint>

extern "C" {

struct EcamEngine;
struct EcamSceneBuffer;

struct EcamVertex {
    float x, y;
    uint8_t rgba[4]; // premultiplied
};

struct EcamTextRun {
    float x, y; // left edge, baseline
    float size;
    uint32_t offset, len; // bytes into EcamSceneData::text
    uint8_t rgba[4];
};

struct EcamSceneData {
    const EcamVertex *vertices;
    size_t vertexCount;
    const uint16_t *indices;
    size_t indexCount;
    const EcamTextRun *runs;
    size_t runCount;
    const char *text; // UTF-8, not terminated
    size_t textLen;
};

// What a screen shows, in terms of the settings Displays and Page.
struct EcamRole {
    int32_t displays, page;
    bool given; // the page follows from the place of the screen
};

// One engine serves all screens. `changed` is called on a background thread.
EcamEngine *ecam_start(void (*changed)(void *), void *context);
void ecam_stop(EcamEngine *);
void ecam_set_notices(const EcamEngine *, uint16_t messages, uint16_t mail, uint16_t other, bool doNotDisturb);
void ecam_set_profile(const EcamEngine *, const char *);
// The units that Plasma is set to: 1 IEC, 2 JEDEC, 3 metric.
void ecam_set_units(const EcamEngine *, int32_t units);
// What a fan controller asks for, and its highest speed; 0 if unknown.
void ecam_set_fan_level(const EcamEngine *, uint32_t rpm, uint32_t most);
void ecam_set_failed_units(const EcamEngine *, const char *);
// Names of the GPUs (0), disks (1) or fans (2), one per line; returns the length.
size_t ecam_names(const EcamEngine *, const EcamSceneBuffer *, uint32_t kind, char *out, size_t size);

// One per screen; a preview stands for the screen at the same place.
EcamSceneBuffer *ecam_scene_new(const EcamEngine *, bool preview);
void ecam_scene_free(const EcamEngine *, EcamSceneBuffer *);
void ecam_set_running(const EcamEngine *, const EcamSceneBuffer *, bool);
void ecam_set_place(const EcamEngine *, const EcamSceneBuffer *, bool present, bool primary, int32_t x, int32_t y);
// `Key=value` lines.
void ecam_configure(const EcamEngine *, const EcamSceneBuffer *, const char *settings);
EcamRole ecam_role(const EcamEngine *, const EcamSceneBuffer *);
// Someone chose a page, so present alerts no longer call up theirs.
void ecam_choose_page(EcamSceneBuffer *);
// Returns what is new in the picture: 1 for the shapes, 2 for the text, 3 for both.
uint32_t ecam_build(const EcamEngine *, EcamSceneBuffer *, float width, float height, float dpr);
EcamSceneData ecam_scene_data(const EcamSceneBuffer *);
}
