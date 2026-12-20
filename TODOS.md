# TODOS

## Tutor

### Routes editor in the web app

**What:** A settings page that edits `routes.toml` with validation, a safe file write and a live router reload.

**Why:** Lets a parent without CLIs switch every chain to `cloud` from the browser, without ssh or a restart.

**Context:** The design (`docs/plans/2026-10-23-tutor-service-design.md`, line 96-97) made routes editable from the web app. The eng review deferred the editor (D3) and kept a read-only per-route usage view. Phase 1 reads `routes.toml` at start from the dotfiles-managed config. Start from the router's config loader and the usage view page. Edits must keep the D27 rule: every route declares a model family, and verify skips the generator's family.

**Effort:** M
**Priority:** P3
**Depends on:** Tutor phase 1 router and usage view; D27 family tags.

### `local` model backend

**What:** Add the `local` route kind (an OpenAI-compatible endpoint on localhost, such as Ollama) to the tutor router.

**Why:** Free, offline calls for trivial tasks such as splitting a word into sounds.

**Context:** Design line 80 and 98-99 list `local`; the eng review deferred it (D1) because no phase 1 task routes to it. The `cloud` adapter already speaks the OpenAI-compatible protocol, so this is likely a config entry plus a family tag (D27) and a health check. Never route `grade` to it.

**Effort:** S
**Priority:** P3
**Depends on:** Tutor phase 1 router.

### grok and hermes CLI adapters

**What:** `cli` adapters for `grok` and `hermes` on gauntlet.

**Why:** Spreads chat, generate and verify load across every subscription.

**Context:** Design line 78 names four CLIs; the eng review shipped only `claude` and `codex` (D11). On gauntlet, `grok --help` shows "Grok Build TUI" with no headless or image flag in its first page of help; `hermes --help` was not read. Each adapter needs a verified headless mode, image input, schema output and lockdown equal to D10 (pinned argv with a unit test, systemd blocks), plus a model family tag (D27).

**Effort:** M
**Priority:** P4
**Depends on:** D10 lockdown pattern; D27 family tags.

## Device

### Verify takeover on OS 3.29.1.0

**What:** Boot g-pad on an rM2 running OS 3.29.1.0, check the `quill: framebuffer …` line logged at `quill/src/quill_c.cpp:47`, and confirm replies draw. Then correct `quill/README.md:37-38`.

**Why:** In 3.29.1.0 `EPScreenModeMap` grew from 48 to 56 bytes (per the elymas/riddle `rm2-port` notes, commit 38ed181). g-pad finds the framebuffer by hooking the QImage constructors (`quill/src/vendor_probe.cpp:101-188`), not by offset, so the shift should not matter. Two risks are untested: the vendor may build zero or two RGB32 QImages (exit 5 or 6), and elymas reports that the `swapBuffers(QRect, …)` overload g-pad uses (`vendor_probe.cpp:205-227`) reads a null buffer. That overload works for us on 3.28 and 3.29.0.153.

**Context:** Do not port elymas's fix (commit 2306912). It scans a fixed offset window and comes from disassembling `libqsgepaper`, which conflicts with `quill/CLEANROOM.md`. The README line "3.29 only added symbols" holds for 3.29.0.153 only.

**Effort:** S
**Priority:** P2
**Depends on:** A tablet on 3.29.1.0.

### Cancellable suspend

**What:** Make the suspend wait non-blocking. A second power press cancels the queued `systemctl suspend`, and pen and touch input stay live while it is pending.

**Why:** `src/main.rs:1747-1797` blocks the loop for up to 90 s (`SUSPEND_WAIT`, `src/power.rs:110-127`) and only polls the power key. A press during that window cannot cancel the job.

**Context:** x-n2o/riddle commit c2085ca does this with a `SuspendRequest` state and pauses animation timers during sleep. The same commit waits for the panel discharge timer before suspending, but its sysfs path (`/sys/bus/i2c/devices/1-0048`) is Paper Pro hardware. Whether the rM2 panel controller vetoes suspend is unverified; g-pad waits 800 ms (`main.rs:1745`). MIT, so porting with attribution is fine.

**Effort:** M
**Priority:** P3
**Depends on:** None.

## Completed
