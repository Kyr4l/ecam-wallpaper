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

// `changed` is called on a background thread.
EcamEngine *ecam_start(void (*changed)(void *), void *context);
void ecam_stop(EcamEngine *);
void ecam_set_running(const EcamEngine *, bool);
// `Key=value` lines for the engine, the scene, or both.
void ecam_configure(const EcamEngine *, EcamSceneBuffer *, const char *settings);
void ecam_set_notices(const EcamEngine *, uint16_t messages, uint16_t mail, uint16_t other, bool doNotDisturb);
void ecam_set_profile(const EcamEngine *, const char *);
// What a fan controller asks for, and its highest speed; 0 if unknown.
void ecam_set_fan_level(const EcamEngine *, uint32_t rpm, uint32_t most);
void ecam_set_failed_units(const EcamEngine *, const char *);
// Names of the GPUs (0), disks (1) or fans (2), one per line; returns the length.
size_t ecam_names(const EcamEngine *, uint32_t kind, char *out, size_t size);

EcamSceneBuffer *ecam_scene_new();
void ecam_scene_free(EcamSceneBuffer *);
// Someone chose a page, so present alerts no longer call up theirs.
void ecam_choose_page(EcamSceneBuffer *);
EcamSceneData ecam_build(const EcamEngine *, EcamSceneBuffer *, float width, float height, float dpr);
}
