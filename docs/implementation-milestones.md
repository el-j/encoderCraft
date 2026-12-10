# Implementation Milestones & Execution Plan

> **Target:** `encoderCraft` (`el-j/encodercraft` → `storytold/encodercraft`)  
> **Prepared for:** el-j / storytold  
> **Status:** M0–M52 implementation complete; v0.1.0-beta.2 release ready  
> **Verification:** 100% CI compliance via `cargo xtask ci` (>300 unit, fuzz, layout, and integration tests passed; strict L0–L7 layers enforced)

---

## 1. Milestone Overview & Sequencing

The development of `encoderCraft` is divided into seven sequential milestones (M0 through M6), designed to build systematically from foundational primitives to full desktop UI and multi-app ecosystem integration.

```mermaid
flowchart LR
    M0["M0: Workspace & Core Models"] --> M1["M1: Demuxing & Format Prober"]
    M1 --> M2["M2: Native Codecs & Filters"]
    M2 --> M3["M3: Queue Engine & Scheduler"]
    M3 --> M4["M4: Presets & Watch Folders"]
    M4 --> M5["M5: egui UI & Preview Monitor"]
    M5 --> M6["M6: CLI, MCP & App Integration"]
```

| Milestone | Title | Focus Area | Est. Agent Hours | Core Deliverables |
|---|---|---|---|---|
| **M0** | Workspace Scaffolding | Foundations & Data Model | 30–50 h | Cargo workspace, `AGENTS.md`, `xtask`, `core` models, error types. |
| **M1** | Ingestion & Prober | Format Detection & Demux | 50–80 h | Stream probers, ISO BMFF / Matroska demuxers, audio decoders. |
| **M2** | Codecs & Transcoders | Pure-Rust Native Engines | 100–160 h | H.264, ProRes, DNx, AV1, EBU R128 loudness, image codecs, USD/glTF. |
| **M3** | Queue & Concurrency | Scheduler & Worker Pool | 60–90 h | Multi-threaded queue, ring buffers, state journaling, cancel flags. |
| **M4** | Presets & Automation | Match-Source & Watchers | 40–70 h | Preset hierarchy, JSON serializer, settle-delay watch folder daemon. |
| **M5** | Desktop egui UI | Media Encoder Interface | 90–140 h | Queue table, preset browser, preview canvas, inspector dialogs. |
| **M6** | Ecosystem Integration | CLI, MCP & Inter-App | 50–80 h | `encodercraft-cli`, `mcp` server, `craft-dispatch`, app PRs. |
| **Total** | | | **420–670 h** | Complete production-ready application. |

---

## 2. Milestone Details

### Milestone 0: Workspace Scaffolding & Core Architecture
**Objective:** Establish the repository structure, non-negotiable safety lints, xtask quality gates, and core domain abstractions.

#### Deliverables:
1. **Workspace Manifest:** Set up root `Cargo.toml` with strict workspace dependencies, package metadata, and unified lints:
   ```toml
   [workspace.lints.clippy]
   unwrap_used = "deny"
   expect_used = "deny"
   panic = "deny"
   unimplemented = "deny"
   todo = "deny"
   unreachable = "deny"
   ```
2. **`xtask` Automation:**
   - `cargo xtask ci`: Runs formatting, clippy with `-D warnings`, unit tests, layer checks, and WASM build verification.
   - `cargo xtask layers`: Enforces layer boundary rules (lower layers cannot depend on higher layers; UI dependencies isolated).
3. **Core Data Structures (`crates/core`):**
   - `CraftJobSpec`: Complete serializable job specification for sources, targets, filters, and notifications.
   - `MediaTimecode`: Frame-accurate SMPTE timecode (drop-frame, non-drop-frame) with rational timebase conversion.
   - `AudioSampleBuffer`: Interleaved and planar 32-bit floating-point audio containers with sample-rate metadata.
   - `VideoFrame`: Strided pixel buffer with format descriptors (RGBA8, RGBA16, RGBAF32, YUV420p, YUV422p10, YUV444p12).
   - `EncoderError`: Comprehensive, non-panicking error enum using `thiserror`.

#### Verification Gate:
- `cargo xtask ci` passes cleanly with zero warnings.
- Unit tests verify timecode parsing, rational arithmetic, and job specification serialization round-trips.

---

### Milestone 1: Ingestion, Demuxers & Probing Engine
**Objective:** Enable `encoderCraft` to inspect any media file, probe its streams, and extract frames/samples without decoding full files upfront.

#### Deliverables:
1. **Media Prober (`crates/demux`):**
   - Quick header sniffing for container types (ISO BMFF, QuickTime, Matroska, WebM, MXF, WAV, AIFF, OpenEXR, TIFF, PNG, glTF, USD).
   - Deep metadata extraction: dimensions, frame rate, duration, pixel format, color primaries, transfer characteristics, audio channel count, bit depth.
2. **Video Demuxing:**
   - Wrap `craft-media` ISO BMFF and Matroska parsers to extract compressed sample packets with presentation timestamps (PTS) and composition offsets (DTS/CTO).
   - Frame seek indexer: builds an in-memory keyframe index for fast random-access scrubbing.
3. **Audio Demuxing & Decoding:**
   - Integrate `soundcraft-audio-io` and `symphonia` for universal decoding of PCM WAV, BWF, AIFF, FLAC, MP3, AAC, and Vorbis into standard planar f32 buffers.
4. **Fuzzing & Hostile Input Tests:**
   - Fuzz probers with truncated, randomized, and corrupted files (`proptest`) ensuring no panic or crash ever occurs.

#### Verification Gate:
- CLI command `encodercraft-cli probe <file>` outputs complete, accurate JSON metadata for all test files in under 5 milliseconds.
- Zero crashes on 10,000 fuzzed inputs.

---

### Milestone 2: Core Transcoding Pipelines & Native Codecs
**Objective:** Assemble the encoding engines, container multiplexers, and digital signal processing (DSP) filters.

#### Deliverables:
1. **Video Codec Integration (`crates/video-codecs`):**
   - Integrate pure-Rust encoders: `filmcraft-h264enc`, `filmcraft-prores`, `filmcraft-dnx`, and `filmcraft-apv`.
   - Integrate `effectcraft-hevcenc`, `effectcraft-av1enc`, and `effectcraft-vp9enc`.
   - Implement motion-JPEG and animated GIF encoders with adaptive palette quantization.
2. **Audio Processing & Loudness (`crates/audio-dsp`):**
   - High-quality polyphase sinc resampler for 44.1 kHz ↔ 48 kHz / 96 kHz conversion.
   - Channel remixing matrix (Mono, Stereo, 5.1 Surround, 7.1).
   - EBU R128 / ITU-R BS.1770 loudness normalization with 4x oversampled True-Peak limiter.
   - Integrate pure-Rust AAC encoder (`filmcraft-aac`), FLAC encoder, and Opus encoder (`effectcraft-opusenc`).
3. **Image & 3D Codecs (`crates/image-codecs`, `crates/spatial-io`):**
   - Multi-layer OpenEXR, 16-bit TIFF, PNG, JPEG, WebP, and AVIF encoders.
   - 3D mesh converters: USD/USDC, glTF 2.0 / GLB, Wavefront OBJ, STL, and PLY.
4. **Multiplexing Layer (`crates/muxers`):**
   - ISO BMFF (MP4/MOV) muxer with timescale normalization, edit lists, and HDR metadata.
   - Matroska (MKV/WebM) EBML chunking and cluster muxer.
   - MXF OP-1a and OP-Atom broadcast muxer.

#### Verification Gate:
- Oracle tests verify encoded MP4, MOV, MKV, and WebM files play cleanly in VLC, QuickTime, and Chrome.
- Output video frame counts, durations, and audio sync match source references within 1 audio sample tolerance.

---

### Milestone 3: The Queue Engine & Concurrency Scheduler
**Objective:** Build the multi-threaded execution queue, ring buffers, priority scheduling, and state persistence.

#### Deliverables:
1. **Worker Pool & Backpressure (`crates/pipeline`):**
   - Bounded crossbeam-channel ring buffer between demuxer and encoder (capped at 8 frames to limit memory footprint).
   - Rayon parallel thread pool for frame filtering, scaling (Lanczos3), and color space conversion.
2. **Atomic Progress & Cancellation:**
   - Atomic fixed-point progress counters (`AtomicU64`) and instantaneous FPS trackers.
   - Real-time cancellation flags (`AtomicBool`) allowing immediate abort without orphan processes.
3. **Queue State Journaling (`crates/engine`):**
   - Atomic state writes (`queue-state.json.tmp` → rename) preserving queue across app restarts or power outages.
   - Automatic recovery of interrupted jobs.
4. **Command Registry (`cmd/*`):**
   - Engine commands: `queue.add`, `queue.remove`, `queue.start`, `queue.pause`, `queue.stop`, `queue.duplicate`, `queue.reorder`.

#### Verification Gate:
- High-stress test: queue 50 parallel jobs, randomly pause, resume, cancel, and kill process; verify zero file corruption and accurate state recovery.

---

### Milestone 4: Preset Registry & Watch Folder Automation
**Objective:** Implement the universal preset system, dynamic "Match Source" evaluator, and automated directory monitoring.

#### Deliverables:
1. **Preset System (`crates/presets`):**
   - Embedded factory presets: Web (YouTube, Vimeo, TikTok), Broadcast (ProRes, DNxHR, MXF), Audio (BWF, FLAC, Podcast), 3D (glTF, USDZ).
   - Dynamic "Match Source" evaluator: interrogates source media and fills dimensions, frame rates, and bitrates automatically.
   - User preset serializer/deserializer: saves custom recipes to `$APP_DATA/encodercraft/presets/`.
2. **Watch Folder Engine (`crates/watch`):**
   - Continuous directory monitoring via `notify` crate with cross-platform FSEvents / inotify support.
   - Three-stage settle-delay protocol: size quiescence check + exclusive lock probe + quiet window.
   - Post-processing router: handles `MoveToProcessed`, `DeleteSource`, and `MoveToErrors` with diagnostic logs.

#### Verification Gate:
- Drop a 2 GB video file over a slow simulated network copy; verify the watcher waits until the write completes before beginning transcode.

---

### Milestone 5: Desktop User Interface & Preview Monitor
**Objective:** Build the complete professional dark-themed desktop application using `egui` and `wgpu`.

#### Deliverables:
1. **Queue Panel:**
   - Hierarchical data table showing source items, child output targets, status badges, progress bars, throughput metrics, and ETA.
2. **Preset Browser:**
   - Searchable, collapsible tree view of factory and user presets; drag-and-drop preset assignment onto queue items.
3. **Interactive Preview Monitor:**
   - Hardware-accelerated frame canvas with interactive scrub bar, In/Out point trimming handles, and frame stepping controls.
   - Side-by-side and split-slider Source vs. Output comparison mode.
4. **Export Settings Inspector:**
   - Modal/drawer dialog for fine-tuning Video, Audio, Effects, Captions, and Metadata parameters.
5. **Theme Tokens & i18n:**
   - Unified ArtCraft dark styling (`theme::Tokens`), HiDPI vector rendering, and multi-language TSV localization catalogs.
6. **Cross-Surface Command Parity (`crates/engine/src/cmd`, `crates/ui-egui`):**
   - Every application command binds to a registered engine `CommandSpec`; queue toolbar and workspace actions use the same IDs as menus, shortcuts, and context menus.
   - Generic command discovery and execution are available through IPC, CLI, and MCP, with registry-coverage and cross-surface tests.

#### Verification Gate:
- Desktop application runs smoothly at 60+ FPS on macOS (Metal), Windows (DirectX 12), and Linux (Vulkan).
- Screenshot validation verifies UI layout matches ArtCraft visual standards.

---

### Milestone 6: Ecosystem Integration, CLI & MCP Server
**Objective:** Unify `encoderCraft` with all sibling applications, command-line environments, and AI agents.

#### Deliverables:
1. **Headless CLI (`apps/encodercraft-cli`):**
   - Command-line syntax: `encodercraft encode <input> -p "YouTube 4K" -o <output>`.
   - Batch conversion and daemon control subcommands.
2. **Model Context Protocol Server (`crates/mcp`):**
   - Exposes tools: `encodercraft_submit_transcode`, `encodercraft_batch_convert`, `encodercraft_get_queue_status`, `encodercraft_list_presets`.
3. **Shared Dispatch Library (`craft-dispatch`):**
   - Lightweight client crate published to `craft-libs/crates/dispatch`.
   - Two-line integration for any Rust application:
     ```rust
     let client = craft_dispatch::Client::connect_default()?;
     client.submit_job(&my_job_spec)?;
     ```
4. **Sibling Application Integrations (PRs):**
   - **FilmCraft:** Add "Queue in EncoderCraft" to the Export mode toolbar.
   - **EffectCraft:** Add "Add to EncoderCraft Queue" in the Render Queue panel.
   - **SoundCraft:** Add "Export via EncoderCraft" for multi-channel stems and podcast LUFS mastering.
   - **PhotoCraft / TextureCraft / DesignCraft:** Add batch export hand-off options.

#### Verification Gate:
- FilmCraft and EffectCraft successfully delegate export jobs to `encoderCraft` via IPC with zero UI lockup.
- AI coding agent successfully queries queue status and submits transcode jobs via MCP.

---

### Milestone 7: Sibling Codec & Upstream Reuse Integration
**Focus:** Connect local pure-Rust exporters from sibling ArtCraft repositories directly into the encoding pipeline, eliminating redundant code.

#### Deliverables:
1. **Local Sibling Path Integration:**
   - Updated root `Cargo.toml` workspace dependencies to link directly to local sibling paths (`../filmcraft`, `../effectcraft`, `../soundcraft`, `../craft-libs`).
   - Configured `[patch."https://github.com/storytold/craft-libs"]` redirecting transitive git dependencies to local working copies.
2. **Video Codecs Wiring (`crates/video-codecs`):**
   - Implemented wrappers implementing `VideoEncoder`:
     - `H264EncoderWrapper` -> `filmcraft-h264enc::Encoder`
     - `ProResEncoderWrapper` -> `filmcraft-prores::Encoder`
     - `HevcEncoderWrapper` -> `effectcraft-hevcenc::Encoder`
     - `Av1EncoderWrapper` -> `effectcraft-av1enc::Encoder`
     - `Vp9EncoderWrapper` -> `effectcraft-vp9enc::Vp9Encoder`
   - Added `crates/video-codecs/src/yuv.rs` providing safe, zero-panic conversion from RGB/RGBA frames to planar YUV 4:2:0 and 4:2:2.
   - Updated `create_video_encoder` dispatcher factory to route to all 7 native codecs.
3. **Audio DSP & Codec Wiring (`crates/audio-dsp`):**
   - Implemented `AacEncoderWrapper` -> `filmcraft-aac::Encoder` (CBR AAC-LC with AudioSpecificConfig generation).
   - Implemented `crates/audio-dsp/src/io.rs` -> `soundcraft-audio-io` (universal audio decode for MP3/FLAC/Ogg/AAC/CAF, and native FLAC & AIFF encoding).
4. **End-to-End Pipeline Expansion (`crates/pipeline`):**
   - Added FLAC and AIFF target execution paths.
   - Dynamic codec routing based on preset names and target containers in MP4/MOV multiplexing.

#### Verification Gate:
- `cargo xtask ci` passes 100% with 94 automated tests, zero clippy warnings, and zero layer violations.
- End-to-end integration tests verify real frame encoding across H.264, ProRes, HEVC, AV1, VP9, AAC, FLAC, and AIFF.

---

### Milestone 8: Multi-Clip Stitching, Captions & Preset Editor
**Focus:** Full AME parity for multi-clip stitching, subtitle sidecar import/export and burn-in, custom preset creation UI, and automated benchmarking.

#### Deliverables:
1. **Multi-Clip Concatenation Engine (`crates/pipeline/src/stitch.rs`):**
   - Implemented `ClipStitcher`: stitches multiple video and audio inputs into continuous timeline outputs.
   - Built `stitch_audio_buffers`: normalizes sample rates, remixes channels, and stitches continuous planar PCM.
   - Built `stitch_video_sequences`: handles resolution scaling with `FrameScaler`, continuous PTS/DTS timeline advances, and multiplexing into MP4/MOV.
   - Extended `SourceDescriptor::StitchedClips` in `crates/core/src/job.rs`.
2. **Sidecar Captions & Video Burn-In (`crates/pipeline/src/captions.rs`):**
   - Integrated `filmcraft-captions` upstream library for subtitle format detection (`detect`), parsing, and serialization.
   - Supports sidecar generation across SubRip (`.srt`), WebVTT (`.vtt`), Scenarist (`.scc`), MacCaption (`.mcc`), and TTML (`.ttml`).
   - Implemented `CaptionBurner`: rasterizes subtitle cues onto video frames with dark pill background and high-contrast typography at frame presentation timestamps.
   - Integrated into `OutputTarget` schema and `TranscodePipeline::execute_target`.
3. **Custom Preset Editor Dialog & Inspector Captions Tab (`crates/ui-egui`):**
   - Built `PresetEditorState` and `render_preset_editor` modal dialog for creating and validating user presets with resolution, bitrate, audio channels, and LUFS targets.
   - Added `Captions` tab to the Export Settings Inspector for toggling open captions burn-in, sidecar generation, and timecode offsets.
   - Added `+ New` button in the Preset Browser and `Preset > Create Encoding Preset...` top menu item.
4. **Automated Benchmarking Suite (`xtask/src/bench.rs`):**
   - Added `cargo xtask bench` command benchmarking throughput and speed factors across Frame Scaler, 3D LUT Color Engine, H.264, ProRes, Audio Sinc Resampling, EBU R128 Loudness, and Caption Burn-In.

#### Verification Gate:
- `cargo xtask ci` passes 100% with 117 automated tests, zero clippy warnings, and zero layer violations.
- Benchmarks verify high-performance real-time multiples across all transcoding operations.

---

### Milestone 9: Hardware Acceleration Bridge, Multichannel Stems & XMP Metadata
**Focus:** Platform hardware acceleration detection & quarantine under ADR 0001, multichannel audio stem extraction, and Adobe XMP/Dublin Core metadata injection.

#### Deliverables:
1. **Hardware Acceleration Bridge (`crates/platform` & ADR 0001):**
   - Implemented `encodercraft-platform` (Layer 3) strictly isolating hardware acceleration under ADR 0001.
   - Detects hardware capabilities across Apple VideoToolbox (Apple Silicon / Intel T2), NVIDIA NVENC, Linux VA-API, and Windows Media Foundation.
   - Transparent zero-panic fallback to pure-Rust software encoders.
2. **Multichannel Audio Stem Export (`crates/pipeline/src/pipeline.rs`):**
   - Implemented `export_audio_stems` supporting `DiscreteMono` (splitting multichannel mix into `{stem}_Stem_L.wav`, `{stem}_Stem_R.wav`, etc.) and `StereoPairs`.
   - Generates compliant EBU Tech 3285 BWF audio files with sample rate and channel layout preservation.
3. **Dublin Core & Adobe XMP Metadata Injection (`crates/core/src/metadata.rs` & `crates/muxers`):**
   - Implemented `XmpMetadata` structure with Dublin Core (`dc:title`, `dc:creator`, `dc:description`, `dc:rights`), XMP (`xmp:CreateDate`, `xmp:ProjectName`), and Dynamic Media (`xmpDM:startTimecode`).
   - Implemented XML/RDF packet serialization and embedded into MP4/MOV via standard Adobe XMP UUID box (`be7acfcb-97a9-42e8-9c71-999491e3afac`) and BWF WAV via `axml` chunk.
   - Added automated sidecar `.xmp` file generation alongside exported media.
4. **Export Settings UI & CLI Enhancements:**
   - Extended egui Export Settings Inspector (`crates/ui-egui/src/inspector.rs`): added hardware acceleration toggle to Video tab, multichannel audio stems selector to Audio tab, and Dublin Core / XMP metadata editor with sidecar toggle to Metadata tab.
   - Extended CLI (`apps/encodercraft-cli`): added `--stems`, `--hardware`, `--xmp-title`, `--xmp-creator`, `--sidecar-xmp`, and `--caption` flags.

#### Verification Gate:
- `cargo xtask ci` passes 100% with 120 automated tests, zero clippy warnings, and zero layer violations.
- Benchmarks verify real-time multipliers across all pipelines.

---

### Milestone 10: Batch Operations, Multi-Selection, Dedicated Watch Folders & Native Pickers
**Focus:** Full Adobe Media Encoder batch queue parity, keyboard selection navigation, unified watch folder management, and native system file pickers.

#### Deliverables:
1. **Multi-Job Batch Selection:**
   - Multi-job selection in Queue Panel (`selected_job_ids`, range select `Shift+Click`, toggle select `Cmd/Ctrl+Click`, select all `Cmd+A`).
   - Batch operations toolbar: Batch Duplicate (`Cmd+D`), Batch Remove (`Delete`/`Backspace`), Batch Status Reset, and Batch Output Target Appending.
   - Batch Preset Application: double-clicking or applying presets from Preset Browser updates all selected jobs simultaneously.
2. **Global Batch Queue Summary:**
   - Real-time batch progress header with total, queued/ready, encoding, completed, and failed job counters plus overall aggregate progress bar.
3. **Dedicated Watch Folders Panel (`crates/ui-egui/src/watch_panel.rs`):**
   - Dual-tab workspace switcher (`[ ≡ Queue ]  [ 📁 Watch Folders ]`).
   - Interactive watch folder configuration table, manual directory rescan trigger, and background settling monitor.
4. **Native File Dialogs (`rfd = "0.17"`):**
   - Multi-file batch add dialog (`Cmd+I`), multi-clip stitching picker, and watch folder directory pickers.

#### Verification Gate:
- `cargo xtask ci` passes 100% with 124 automated tests, zero clippy warnings, and zero layer violations.

---

### Milestone 11: Background Workers, Preferences, Activity Log & Context Menus
**Focus:** Non-blocking background worker execution, user preferences persistence, activity audit log, and right-click context menus.

#### Deliverables:
1. **Asynchronous Background Execution Worker:**
   - Implemented `QueueManager::start_background_worker` maintaining lock-free 20 Hz progress polling while keeping the UI responsive at 60 FPS.
2. **Interactive Preferences Modal (`crates/ui-egui/src/prefs_dialog.rs`):**
   - `Edit > Preferences...` (`Cmd+,`) modal configuring queue completion chime, auto-start on submission, parallel worker count, and default destination directories.
3. **Persistent Activity Audit Log (`crates/ui-egui/src/log_dialog.rs`):**
   - `File > Show Encoding Log...` (`Cmd+L`) modal displaying searchable transcode history, execution durations, status badges, and copy-to-clipboard export.
4. **Context Menus:**
   - Right-click context menus on queue jobs and target rows for "Reveal in Finder/Explorer", "Copy Output Path", "Inspect Settings", "Duplicate", and "Stitch Selected Clips".
5. **CLI & MCP Extensions:**
   - Added CLI `queue start`, `queue pause`, `queue clear`, and `queue log` commands.
   - Added MCP `encodercraft_get_log` and `encodercraft_set_output_dir` AI agent tools.

#### Verification Gate:
- `cargo xtask ci` passes 100% with 125 automated tests, zero clippy warnings, and zero layer violations.

---

### Milestone 12: ArtCraft Procedural Vector Icon System & Brand Alignment
**Focus:** Clean-room procedural vector icon painter (`Pen16`), removal of non-rendering Unicode strings/emojis, and repo rename to canonical `encoderCraft`.

#### Deliverables:
1. **Procedural Vector Icon System (`crates/ui-egui/src/icons.rs`):**
   - Implemented `Pen16` pixel-snapped vector painter on a 16×16 grid (`crisp`, `stroke_w`, `snap_pos`, `line`, `closed`, `fill`, `rect`, `rect_fill`, `circle`, `dot`, `arc`).
   - Defined `Icon` enum covering `Play`, `Pause`, `Stop`, `StepBack`, `StepFwd`, `Plus`, `Minus`, `Trash`, `Duplicate`, `ArrowUp`, `ArrowDown`, `Reset`, `ChevronRight`, `ChevronDown`, `ChevronLeft`, `Folder`, `Gear`, `Search`, `Preset`, `Link`, `Clock`, `Check`, `Close`, `Sliders`, `ListView`, and `Info`.
   - Reusable `button`, `button_with_label`, `small_button`, and `icon_label` widgets supporting hover, active, and pressed states with theme token integration.
2. **Theme Tokens Expanded (`crates/ui-egui/src/theme.rs`):**
   - Added `icon`, `icon_active`, `hover`, `pressed`, and `radius_sm` tokens across `Tokens::dark()` and `Tokens::high_contrast()`.
3. **Replaced All Unicode Placeholders:**
   - Cleanly replaced raw Unicode strings and emoji symbols across queue panel, preview transport, watch folders, preset browser, logs dialog, preferences, dual drop zones, and workspace navigation tabs.
4. **Repository Brand Alignment:**
   - Standardized repository naming to canonical ArtCraft convention: `encoderCraft` (`github.com/el-j/encoderCraft`).

#### Verification Gate:
- `cargo run -p xtask -- ci` passes 100% with formatting, zero clippy warnings, zero layer violations, and all automated tests.
- Desktop UI displays razor-sharp vector icons across all panels without reliance on platform emoji fonts.

---

### Milestone 13: Centralize Media Codecs in `craft-libs` & Avid DNxHR Integration
**Objective:** Unify all clean-room, pure-Rust media codecs into `craft-libs` as the One True Source for the ArtCraft ecosystem, and wire Avid DNxHR/DNxHD into `encoderCraft`.

#### Deliverables:
1. **Upstream Codecs in `craft-libs`:**
   - Added `craft-dnx`: Pure-Rust SMPTE ST 2019-1 Avid DNxHD/DNxHR progressive CBR encoder and full-profile decoder.
   - Added `craft-opus`: Pure-Rust RFC 6716 / RFC 8251 Opus audio packet parser and decoder.
   - Added `craft-vp8`: Pure-Rust RFC 6386 VP8 frame decoder.
   - Re-exported via `craft-codecs` and pushed branch `feat/centralize-media-codecs` to `git@github.com:el-j/craft-libs.git`.
2. **`encoderCraft` Codec Integration:**
   - Wired `craft-dnx` into `encodercraft-video-codecs` with `DnxEncoderWrapper`.
   - Connected `VideoCodecKind::DnxHd` in `create_video_encoder` and `TranscodePipeline`.
   - Added factory presets: `"Avid DNxHR HQ 1080p"` and `"Avid DNxHR HQX 4K (10-bit)"`.

---

### Milestone 14: Media Stream Classification & Ingestion Format Guardrails
**Objective:** Intelligently detect media stream payloads on ingestion, preventing mismatched codec applications (e.g. converting an MP3 to an MP4 video).

#### Deliverables:
1. **Media Stream Kind Classification (`crates/core`, `crates/demux`):**
   - Defined `MediaStreamKind`: `AudioOnly`, `VideoWithAudio`, `VideoOnly`, `StillImage`, `ImageSequence`, `Spatial3D`, `Unknown`.
   - Implemented `classify_stream_kind` analyzing elementary streams with file extension fallback.
2. **Smart Ingestion Routing (`crates/ui-egui/src/app.rs`):**
   - `add_file_job` auto-selects `.wav` and `"Broadcast Wave BWF (-23 LUFS)"` for audio-only files (`.mp3`, `.wav`, `.flac`, `.aiff`, `.ogg`, `.m4a`).
   - Auto-selects `.glb` and `"glTF 2.0 Binary (.glb)"` for 3D spatial models.
   - Auto-selects `.mp4` and `"Match Source - High Bitrate"` for video containers.
3. **Format Guardrails (`crates/ui-egui/src/preset_browser.rs`, `queue_panel.rs`):**
   - Disables video preset application on audio-only files with clear warning badges.
   - Dynamically targets matching container types when clicking `+ Add Output`.

---

### Milestone 15: Desktop Viewport Clamping & Bounded Action Popups
**Objective:** Ensure all queue row action menus, context dialogs, and dock sidebars remain strictly inside window bounds without overflow or clipping.

#### Deliverables:
1. **Anchored Popups with Upward Flipping (`crates/ui-egui/src/queue_panel.rs`):**
   - Replaced unconstrained `ui.menu_button("•••")` with an anchored `egui::Area` popup clamped to `ctx.input(|i| i.raw.screen_rect)`.
   - Automatically flips upward when items are located near the bottom of the window.
   - Handled outside clicks and `Escape` key dismissal.
2. **Horizontal Ellipsis Truncation:**
   - Truncated source names (>38 chars) and output target paths (>32 chars) with hover tooltips, preventing row expansion.
3. **Sidebar Dock Constraints:**
   - Set `.min_size(260.0).max_size(480.0)` on the right dock.

#### Verification Gate:
- `cargo run -p xtask -- ci` passes 100% with formatting, zero clippy warnings, zero layer violations, and all automated tests passing.

---

### Milestone 16: Universal Cross-Field Media Matrix, Audio/Vector/Document Ingestion & Transformation
**Objective:** Expand `encoderCraft` beyond audio/video/3D into a universal media transformation engine handling lossless audio (FLAC, OGG, MP3), 2D vector graphics (SVG, AI, EPS), and page layout documents (PDF, DOCX, IDML, INDD, EPUB).

#### Deliverables:
1. **Stream Classification & Sniffing Extensions (`crates/core`, `crates/demux`):**
   - Added `Vector2D` and `Document` variants to `MediaStreamKind`.
   - Added `OggAudio`, `Mp3`, `Svg`, `Docx`, `Idml` variants to `ContainerType`.
   - Added magic-byte sniffing for DOCX/PPTX/XLSX (ZIP PK), IDML (designmap.xml), EPUB, InDesign binary (`INDD`), Illustrator (`AI` with `/AIPrivateData`), PostScript/EPS (`%!PS-Adobe`), Photoshop (`8BPS`), and BMP (`BM`).
   - Extended `classify_stream_kind` with comprehensive MIME/file extension mappings.
2. **Audio Decoding & Cross-Transcoding Pipeline (`crates/audio-dsp`, `crates/pipeline`):**
   - Added `load_source_audio` dynamically reading file source bytes and decoding MP3, FLAC, Ogg Vorbis, AAC, CAF, WAV, and AIFF into planar float buffers.
   - Connected `execute_audio_flac`, `execute_audio_aiff`, and `execute_audio_wav` to transcode real incoming audio samples with channel remixing and loudness normalization.
3. **Vector & Document Transformation Pathways (`crates/pipeline`):**
   - Implemented `execute_vector_svg` transcoding vector sources to clean, well-formed SVG.
   - Implemented `execute_document_pdf` with valid, clean-room ISO 15930 PDF 1.7 generation and XMP metadata inclusion.
4. **Factory Presets & UI Guardrails (`crates/presets`, `crates/ui-egui`):**
   - Added factory presets: `"Lossless FLAC Master (24-bit 48kHz)"`, `"Apple Lossless AIFF (24-bit 48kHz)"`, `"Web Vector SVG (Optimized)"`, and `"Print-Ready PDF/X-4"`.
   - Added `PresetCategory::Vector` and `PresetCategory::Document` filter chips in Preset Browser.
   - Enhanced format guardrails preventing video preset applications on audio-only or document/vector files without explicit rasterization.

#### Verification Gate:
- `cargo run -p xtask -- ci` passes 100% with all 129 automated tests, zero clippy warnings, zero layer violations.
- Synthetic regression tests verify cross-format audio transcode (FLAC -> WAV), Vector transcode (SVG), and Document transcode (DOCX -> PDF).

---

### Milestone 17: Universal 3D Spatial & Raster Image Transcoding Pipelines
**Objective:** Complete universal transcode coverage for 3D polygon mesh models (glTF/GLB, Wavefront OBJ, binary STL, binary PLY, Pixar USDZ) and raster image formats (PNG, TIFF, OpenEXR, BMP) with dimensional scaling and format guardrails.

#### Deliverables:
1. **3D Mesh Serializers & Parsers (`crates/spatial-io`):**
   - Implemented `parse_glb` parsing Khronos binary glTF 2.0 containers into `TriangleMesh`.
   - Implemented `write_usda` and `write_usdz` packaging 3D meshes into Apple AR Quick Look `.usdz` archives.
   - Added container types: `ContainerType::Obj`, `ContainerType::Stl`, `ContainerType::Ply`.
2. **Raster Image Codecs (`crates/image-codecs`):**
   - Implemented `encode_bmp` and `decode_bmp` for uncompressed Windows Bitmap (BMP) images.
   - Added container types: `ContainerType::Png`, `ContainerType::Tiff`, `ContainerType::OpenExr`, `ContainerType::Bmp`.
3. **Execution Pipelines (`crates/pipeline`):**
   - Implemented `execute_spatial_3d` routing mesh models across GLB, OBJ, STL, PLY, and USDZ.
   - Implemented `execute_image_transcode` decoding source raster images, applying `FrameScaler` resampling, and encoding to PNG, TIFF, OpenEXR, or BMP.
4. **Factory Presets & UI Controls (`crates/presets`, `crates/ui-egui`):**
   - Added 3D presets: `"Wavefront OBJ (.obj)"`, `"3D Print Binary STL (.stl)"`, `"Stanford Polygon PLY (.ply)"`, `"Apple AR Quick Look USDZ (.usdz)"`.
   - Added image presets: `"Still Image PNG (Lossless)"`, `"Broadcast TIFF (16-bit RGB)"`, `"VFX OpenEXR (Half Float)"`, `"Windows Bitmap BMP (Uncompressed)"`.
   - Added `PresetCategory::StillImage` category filter chip in the Preset Browser.

#### Verification Gate:
- `cargo run -p xtask -- ci` passes 100% with all 135 automated tests, zero warnings, and full layer compliance.
- Integration tests verify OBJ -> USDZ, OBJ -> GLB, BMP -> PNG, and BMP -> TIFF conversions.

---

### Milestone 18: Upstream Codec Alignment & Sibling Ecosystem Sync (2026-11-02)
**Objective:** Synchronize and align `encoderCraft` with upstream `storytold/craft-libs#504` and sibling creative apps (`filmcraft`, `effectcraft`, `soundcraft`), addressing maintainer review feedback and establishing clean domain boundaries.

#### Deliverables:
1. **Upstream Review Resolution (`storytold/craft-libs#504`):**
   - Decoupled video codecs from audio to prevent duplicate ownership with the active `#439–#448` (`craft-audio`) PR series.
   - Refined `craft_testkit::with_deadline` to enforce worker thread execution timeouts under `CRAFT_TEST_TIMEOUT_SECS` and `FILMCRAFT_HOSTILE_TIMEOUT_SECS`.
   - Added dedicated GitHub Actions CI workflows for each video crate (`h264enc`, `prores`, `hevcenc`, `av1enc`, `vp9enc`, `vp8`, `dnx`, `testkit`, `codecs`).
2. **Sibling Migration Documentation Sync:**
   - Updated `storytold/filmcraft#3941` (`docs/codecs-migration-to-craft-libs.md`) reflecting #504 video and #443-#444 AAC audio locations.
   - Updated `storytold/soundcraft#1275` (`docs/codecs-migration-to-craft-libs.md`) mapping audio I/O and codecs to the #439–#448 `craft-audio` stack.
   - Updated `storytold/effectcraft#2814` (`docs/codecs-migration-to-craft-libs.md`) clarifying `craft-codecs` video umbrella scope.
3. **`encoderCraft` Workspace Decoupling:**
   - Updated root `Cargo.toml` and patches to source video codecs from `craft-libs#504` and audio from sibling repositories (`filmcraft-aac`, `soundcraft-audio-io`).
   - Verified seamless, zero-breaking changes across all pipeline transcode operations.

#### Verification Gate:
- `cargo run -p xtask -- ci` passes 100% with all 135 automated tests, zero clippy warnings, zero layer violations.
- All 5 repositories (`encoderCraft`, `craft-libs`, `filmcraft`, `soundcraft`, `effectcraft`) clean and synced to remote forks/origins.

---

### Milestone 19: Broadcast MXF OP1a / OP-Atom Multiplexing & Simultaneous A/V Multiplexing (2026-11-02)
**Objective:** Achieve full broadcast television and post-production NLE parity by implementing SMPTE ST 377-1 MXF OP1a / OP-Atom multiplexing and simultaneous Audio-Video track multiplexing across MP4/MOV, MXF, and MKV/WebM.

#### Deliverables:
1. **Broadcast MXF Multiplexer (`crates/muxers/src/mxf.rs`):**
   - Implemented `MxfMuxer` backed by `filmcraft-mxf` supporting SMPTE ST 377-1 OP1a (frame-wrapped VC-3 DNxHD/HR, Apple ProRes, H.264/AVC + Broadcast Wave PCM) and OP-Atom (clip-wrapped).
   - Upgraded `encodercraft-demux` (`crates/demux/src/probe.rs`) to inspect MXF picture/sound tracks, package names, and SMPTE start timecodes.
2. **Simultaneous Audio-Video Multiplexing (`crates/pipeline/src/pipeline.rs` & `crates/muxers/src/mp4.rs`):**
   - Upgraded `Mp4Muxer::add_video_stream` to construct typed `CodecConfig` (`Avc`, `Hevc`, `Av1`, `Vp9`, `Jpeg`) so visual sample entries (`stsd`) include full `VideoParams`.
   - Wired AAC-LC audio encoding (`AacEncoderWrapper`) into `execute_video_mp4` and PCM audio into `execute_video_mxf` and `execute_video_mkv`.
3. **Factory Presets (`crates/presets/src/factory.rs`):**
   - Added `"Broadcast MXF OP1a DNxHR HQ"` and `"Avid Media Composer MXF OP-Atom"`.

---

### Milestone 20: Real Video Demuxing & Decoding Loop with In/Out Trim (2026-11-02)
**Objective:** Complete end-to-end real video frame demuxing and decoding for MP4/MOV, MKV/WebM, and MXF containers with frame-accurate In/Out point trimming and exhaustive container routing.

#### Deliverables:
1. **Pure-Rust Video Packet Decoders (`crates/video-codecs/src/decoder.rs`):**
   - Implemented `decode_prores_packet` (`craft-prores`), `decode_dnx_packet` (`craft-dnx`), `Vp8DecoderWrapper` (`craft-vp8`), and `decode_video_packet_auto`, converting planar YUV 4:2:0 / 4:2:2 / 4:4:4 (8/10/12-bit) to `Rgb8` `VideoFrame`s.
2. **Container Video Demuxing & Trimming (`crates/pipeline/src/pipeline.rs`):**
   - Implemented `load_source_video_frames` and `decode_container_video_frames` demuxing real video samples from ISO BMFF (MP4/MOV), Matroska (MKV/WebM), MXF, and BMP sources with `start_tick` and `duration_ticks` In/Out point trimming.
   - Exhaustively covered all 27 `ContainerType` variants in `TranscodePipeline::execute_target` without a wildcard fallback.

---

### Milestone 21: Desktop UI Format Controls, Preview Monitor & Trim Persistence (2026-11-02)
**Objective:** Expose every container and codec in the Desktop UI and connect the Preview Monitor's In/Out trim controls directly to the queue engine.

#### Deliverables:
1. **Full Container & Codec Selection (`crates/ui-egui/src/inspector.rs`, `preset_editor.rs`):**
   - Exposed all 27 `ContainerType` variants in both the Export Settings Inspector and Custom Preset Editor, along with `"DNxHR"`, `"MJPEG"`, and `"Opus"` codec options.
2. **Interactive Preview Monitor & Trim Persistence (`crates/ui-egui/src/preview_panel.rs`, `app.rs`, `crates/engine/src/queue.rs`):**
   - Added `QueueManager::set_job_trim_range` persisting `start_tick`, `duration_ticks`, and `timebase` onto queued jobs.
   - Enhanced `render_preview_panel` with SMPTE reference color bars, animated playhead scanline, In/Out trim range indicator bar, and automatic synchronization with the selected queue job.

---

### Milestone 22: Universal 14-App ArtCraft Sibling Origin Badges (2026-11-02)
**Objective:** Complete visual queue badge recognition for all 14 ArtCraft sibling applications (`el-j/encoderCraft#1`).

#### Deliverables:
1. **14-App Client Origin Badges (`crates/ui-egui/src/queue_panel.rs`):**
   - Distinct semantic badge coloring for `FilmCraft`, `EffectCraft`, `SoundCraft`, `PhotoCraft`, `VectorCraft`, `DesignCraft`, `PdfCraft`, `FigCraft`, `CadCraft`, `DeckCraft`, `SolidCraft`, `WordCraft`, `TextureCraft`, `GridCraft`, and `LightCraft`.

---

### Post-alpha.1 Recovery: M24 Real Video Transcode

- [x] **M24** – FilmCraft decoding and sample-derived container timing; decoder coverage (#15); preset/container conformance and faststart (#18); bounded decode/convert/encode stages, reusable frame buffers, windowed audio, cancellation-safe atomic outputs, rotation/scaling/frame-rate conversion, configurable pipeline memory limits, ETA, and high-depth RGBAF32 processing (#17). Match Source chooses 10-bit HEVC for >8-bit sources, while unsupported HDR/gamut reductions require consent. Release measurements and the upstream decoder-cache limitation are documented in `docs/file-format-matrix.md`.

### Milestone 30: Universal Format Expansion & ArtCraft Bidirectional Conversion
**Objective:** Expand `encoderCraft` into the centralized universal media conversion and transcoding nexus across all ArtCraft creative applications and standard/proprietary commercial formats without greenfield codec reinvention. Tracked under Epic [#69](https://github.com/el-j/encoderCraft/issues/69) in [Milestone 8](https://github.com/el-j/encoderCraft/milestone/8).

#### Deliverables & Sub-Tasks:
1. [x] **Core & Demux Sniffer ([#70](https://github.com/el-j/encoderCraft/issues/70)) (Completed 2026-11-04):**
   - Universal `ContainerType` and `MediaStreamKind` variants for all Adobe formats (`INDD`, `PSD`, `PSB`, `AEP`, `AI`, `PRPROJ`, `SESX`), CAD formats (`DXF`, `DWG`, `HPGL`), and native ArtCraft formats (`.designcraft`, `.photocraft`, `.vectorcraft`, `.effectcraft`, `.filmcraft`, `.soundcraft`, `.cadcraft`, `.anicraft`).
   - Magic-byte container sniffing and `ContainerType::valid_conversion_targets` smart matrix.
2. [x] **CAD & Technical Drafting Pipeline ([#71](https://github.com/el-j/encoderCraft/issues/71)) (Completed 2026-11-04):**
   - Ingest & convert AutoCAD DXF/DWG and HPGL plotter files via `cadcraft-dxf`, `cadcraft-dwg`, `cadcraft-io` into `CadDrawing` IR, `.cadcraft`, SVG, and blueprint PDF.
3. [x] **Prepress & Publication Pipeline ([#72](https://github.com/el-j/encoderCraft/issues/72)) (Completed 2026-11-04):**
   - Ingest InDesign `.indd` via `storytold/indd-utils` into `DocumentCanvas` IR; bidirectional `.designcraft` <-> `IDML` / `PDF/X-4` / `EPUB 3` via `designcraft-idml` and `designcraft-pdf`.
4. [x] **Layered Graphics & Photography Pipeline ([#73](https://github.com/el-j/encoderCraft/issues/73)) (Completed 2026-11-04):**
   - Ingest & write Photoshop `.psd` / `.psb` with full layer trees via `photocraft-psd`; bidirectional conversion with `.photocraft`, multi-channel OpenEXR, BigTIFF, and DDS GPU texture maps.
5. [x] **Vector Graphics & Illustration Pipeline ([#74](https://github.com/el-j/encoderCraft/issues/74)) (Completed 2026-11-04):**
   - Ingest Illustrator `.ai` (PDF stream + PGF/AI5 layers) via clean-room parser; bidirectional conversion with `.vectorcraft` native binary container (`\x89CRAFT\x00\x01V`), W3C SVG 2.0, PostScript EPS, print PDF, text-to-outlines conversion, and AutoCAD DXF interop.
6. [x] **Motion Graphics & NLE Timeline Pipeline ([#75](https://github.com/el-j/encoderCraft/issues/75)) (Completed 2026-11-04):**
   - Ingest After Effects `.aep` RIFX chunk trees via `effectcraft-aep` clean-room parser (render to ProRes/H.264 or convert to `.effectcraft` binary container `\x89CRAFT\x00\x01E` and W3C Lottie JSON).
   - Ingest Premiere Pro `.prproj` gzipped XML via `filmcraft-prproj` clean-room parser (batch render sequences or convert to `.filmcraft` binary container `\x89CRAFT\x00\x01F`, Final Cut Pro XML `fcpxml` v1.9, and OpenTimelineIO `.otio`).
7. **Audio DAW & Multitrack Pipeline ([#76](https://github.com/el-j/encoderCraft/issues/76)):**
   - Ingest Audition `.sesx` sessions via `soundcraft-audio-io` and `soundcraft-dsp`; bidirectional conversion with `.soundcraft` and discrete BWF stems with EBU R128 loudness.
8. **UI Inspector & Headless CLI Integration ([#77](https://github.com/el-j/encoderCraft/issues/77)):**
   - Dynamic tab visibility and smart destination filtering in Export Settings Inspector.
   - Sequence/composition selection picker for multi-timeline project files.
   - Page-range and layer pickers (Layout / CAD / Layers tabs) fed by a source inventory; the same selection is available as `--sequence`, `--pages` and `--layers` and shown by `probe`.
   - CLI `encodercraft convert <input> --to <format> -o <output>` subcommand.

---

### Milestone 31: UI Density, Spacing & Layout Parity
**Objective:** Calibrate all egui panels to match the exact density, padding, alignment, and visual hierarchy of Adobe Media Encoder 2026. Tracked under Milestone [M31 - UI Density, Spacing & Layout Parity](https://github.com/el-j/encoderCraft/milestone/10).

#### Deliverables & Sub-Tasks:
1. [x] **Panel Insets & Heading Removal ([#131](https://github.com/el-j/encoderCraft/issues/131), [#132](https://github.com/el-j/encoderCraft/issues/132), PR [#151](https://github.com/el-j/encoderCraft/pull/151)):**
   - Standardized uniform 8px padding (`tokens.panel_inset`) across all dock panels; removed redundant titles.
2. [x] **Compact Queue Toolbar & Footer ([#133](https://github.com/el-j/encoderCraft/issues/133), [#134](https://github.com/el-j/encoderCraft/issues/134), PR [#152](https://github.com/el-j/encoderCraft/pull/152)):**
   - Single-row compact toolbar; pinned footer with Auto Shutdown, renderer selector, and overall progress; `QueueColumnWidths` alignment.
3. [x] **Preset Browser Tree Hierarchy ([#135](https://github.com/el-j/encoderCraft/issues/135), PR [#153](https://github.com/el-j/encoderCraft/pull/153)):**
   - Expandable tree hierarchy for System/User presets, full-width search, human-readable format and codec display names.
4. [x] **Media Browser Sidebar Tree & Zoom ([#136](https://github.com/el-j/encoderCraft/issues/136), PR [#154](https://github.com/el-j/encoderCraft/pull/154)):**
   - Left collapsible location sidebar, flat column headers (`MediaBrowserColumnWidths`), status bar with item count and zoom slider.
5. [x] **Hardware Renderer Auto-Detection ([#137](https://github.com/el-j/encoderCraft/issues/137), PR [#155](https://github.com/el-j/encoderCraft/pull/155)):**
   - Runtime GPU/hardware encoder discovery in `crates/platform` with persistent UI selection in the queue footer.
6. [x] **Visual Regression Metrics Harness ([#138](https://github.com/el-j/encoderCraft/issues/138)):**
   - Headless test assertions validating panel insets, row heights, and strict header-to-cell column alignment (`test_layout_metrics.rs`).
7. [x] **Parity Honesty Audit & Calibration ([#150](https://github.com/el-j/encoderCraft/issues/150)):**
   - Calibrated `target-app-parity.md` with explicit verified/partial statuses, measured pixel dimensions, and Milestone 31–34 roadmap tracking.

---

### Milestone 32: Export Settings Inspector & Effects Pipeline
**Objective:** Complete export settings inspector parity with Adobe Media Encoder: Effects pipeline (Timecode overlay, Name overlay, Watermark, Video limiter, SDR conform), source crop, split compare preview, and bitrate controls. Tracked under Milestone [M32 - Export Settings Inspector & Effects Pipeline](https://github.com/el-j/encoderCraft/milestone/10).

#### Deliverables & Sub-Tasks:
1. [x] **Burn-In Timecode Overlay (BITC) ([#139](https://github.com/el-j/encoderCraft/issues/139)):**
   - SMPTE timecode burn-in overlay with configurable anchor position, scale, opacity, and custom starting timecode.
2. [x] **Image Watermark Overlay ([#140](https://github.com/el-j/encoderCraft/issues/140)):**
   - Transparent PNG/raster watermark compositing, relative scale, opacity, and anchor positions.
3. [x] **Name Overlay & Broadcast Video Limiter ([#141](https://github.com/el-j/encoderCraft/issues/141)):**
   - Dailies text burn-in with source/output filename tokens; broadcast video limiter clamping IRE 100 / IRE 103 with configurable soft knee rolloff.
4. [x] **SDR Conform HDR Tone-Mapping ([#142](https://github.com/el-j/encoderCraft/issues/142)):**
   - Extended Reinhard tone-mapping curve in `encodercraft-color` mapping HLG/PQ HDR to Rec.709 SDR with highlight preservation.
5. [x] **Source vs Output Compare View & Interactive Crop ([#143](https://github.com/el-j/encoderCraft/issues/143)):**
   - Inspector preview with Source, Output, and Split Compare modes with interactive slider; letterbox/pillarbox source crop margins.

---

### Milestone 33: Queue Automation, Watch Folder Depth & Preferences
**Objective:** Match Adobe Media Encoder preferences and automated batch queue behaviors: auto-start queue on idle timeout, output filename auto-incrementing on collision, 1-to-N watch folder routing, source file archiving, and completion chime alert. Tracked under Milestone [M33 - Queue Automation, Watch Folder Depth & Preferences](https://github.com/el-j/encoderCraft/milestone/11).

#### Deliverables & Sub-Tasks:
1. [x] **Auto-Start Queue on Idle Timeout ([#144](https://github.com/el-j/encoderCraft/issues/144)):**
   - Inactivity tracker for mouse and keyboard interactions (`last_user_interaction`).
   - Configurable in Preferences -> General (toggle and idle minutes slider).
   - Automatically kicks off transcoding when the queue has pending jobs and user is idle.
2. [x] **Automatic File Name Incrementing ([#145](https://github.com/el-j/encoderCraft/issues/145)):**
   - Output collision resolver (`resolve_unique_output_path`) appending `_1`, `_2`, etc. when destination files already exist on disk.
   - Configurable via Preferences -> General (`increment_output_filename`).
3. [x] **Watch Folder Multi-Target Routing & Archiving ([#146](https://github.com/el-j/encoderCraft/issues/146)):**
   - 1-to-N output preset assignments with per-target destination subfolders.
   - Post-processing actions: `LeaveInPlace`, `MoveToProcessed (/Source/)`, `MoveToArchive (/Archive/YYYY-MM-DD)`, and `DeleteSource`.
   - Auto-encode toggle in Watch Folders panel and Preferences.
4. [x] **Completion Chime Alert & Remove Completed on Exit ([#147](https://github.com/el-j/encoderCraft/issues/147)):**
   - Non-blocking audio notification on queue completion (`play_completion_chime`) using OS-native system sound or alert.
   - Queue clean-up on exit (`remove_finished_on_exit`) clearing completed jobs from the journal.

---

### Milestone 34: Audio Channel Mapping & Broadcast MXF Profiles
**Objective:** Deliver full multichannel audio matrix routing and broadcast compliance profiles (Sony XDCAM HD422, Panasonic AVC-Intra, DPP AS-11, AMWA AS-10) in MXF OP-1a with 8-channel uncompressed 24-bit 48 kHz PCM audio. Tracked under Milestone [M34 - Audio Channel Mapping & Broadcast MXF Profiles](https://github.com/el-j/encoderCraft/milestone/12).

#### Deliverables & Sub-Tasks:
1. [x] **Multichannel Matrix Router & Channel Mapping ([#148](https://github.com/el-j/encoderCraft/issues/148)):**
   - Multichannel matrix router data model (`AudioChannelMapping`) and track layouts (`AudioTrackLayout::DiscreteMono`, `StereoPairs`, `Surround51`, `Surround71`).
   - Interactive matrix cross-routing grid in Inspector UI Audio tab.
   - Pipeline routing execution (`apply_audio_matrix`) supporting arbitrary M x N cross-routing and gain trimming.
2. [x] **Broadcast Delivery MXF Profiles ([#149](https://github.com/el-j/encoderCraft/issues/149)):**
   - Sony XDCAM HD422 1080 (50 Mbps) in MXF OP-1a with 8-channel 24-bit PCM.
   - Panasonic AVC-Intra 100 1080 in MXF OP-1a with 8-channel 24-bit PCM.
   - DPP AS-11 UK HD Delivery (1080/25p with EBU R128 -23 LUFS audio).
   - AMWA AS-10 Broadcast Shim (50 Mbps 1080 with ATSC A/85 -24 LUFS audio).

---

### Milestone 35: Source Properties, Quick Preset Switcher & Stitch Dialog
**Objective:** Deliver modal essence viewer dialog (Cmd+I), in-place queue format and preset quick-switch popups, and interactive clip stitching dialog. Tracked under Milestone [M35 - Source Properties, Quick Preset Switcher & Stitch Dialog](https://github.com/el-j/encoderCraft/milestone/13).

#### Deliverables & Sub-Tasks:
1. [x] **Source Properties Essence Inspection Modal Dialog ([#160](https://github.com/el-j/encoderCraft/issues/160)):**
   - Modal stream essence viewer dialog (`SourcePropertiesDialog`, Cmd+I).
   - Probes file size, container format, video dimensions, pixel aspect ratio, frame rate, codec, bit depth, color space primaries/transfer/matrix/range, audio sample rate, channels, bit depth, duration, and timecode.
   - One-click formatted technical metadata clipboard export ("Copy Information") and reveal in default file manager.
2. [x] **Inline Format and Preset Quick-Switch Popups in Queue Table ([#161](https://github.com/el-j/encoderCraft/issues/161)):**
   - Table-level interactive dropdown selectors directly on queue summary row.
   - Format combo with auto-extension sync and default preset matching.
   - Preset combo with container compatibility filtering and "Custom Export Settings..." link.
3. [x] **Interactive Stitch Clips Destination and Preset Dialog ([#162](https://github.com/el-j/encoderCraft/issues/162)):**
   - Interactive sequence assembly modal with Up/Down clip re-ordering.
   - Destination file path picker and target preset dropdown.
   - Stitched sequence item expansion in Queue table showing individual sequence clips.

---

### Milestone 36: UI Table Column Locking, Spacing Precision & Theme Neutrality
**Objective:** Deliver strict column boundary locking for Queue, Media Browser, and Preset Browser, standard ISO timestamps, adaptive column sizing, and Adobe reference neutral grey Medium Dark theme. Tracked under Milestone [M36 - UI Table Column Locking, Spacing Precision & Theme Neutrality](https://github.com/el-j/encoderCraft/milestone/14).

#### Deliverables & Sub-Tasks:
1. [x] **Strict Table Column Locking & Bounded Clipping in Queue Panel ([#164](https://github.com/el-j/encoderCraft/issues/164)):**
   - Implemented `render_column_cell` with fixed allocation width and strict clipping rect, preventing any cell widget or long source text from expanding parent row layout bounds.
   - Dynamic source name truncation proportional to remaining source column pixel width.
   - Pixel-perfect vertical alignment across table header, summary parent rows, multi-target child rows, and stitched sequence segments.
   - Synthetic regression test `test_render_column_cell_strict_bounds` verifying layout invariance against arbitrarily long child content.
2. [x] **Media Browser Standard Timestamps (YYYY-MM-DD HH:MM) & Label Truncation ([#165](https://github.com/el-j/encoderCraft/issues/165)):**
   - Formatted Date Modified column using standard ISO date/time format (`YYYY-MM-DD HH:MM`) via `chrono`.
   - Added `.truncate()` to Name, Type, Size, and Date labels preventing horizontal overflow.
   - Calibrated column width allocations (`name: flex`, `kind: 70px`, `size: 65px`, `date: 115px`).
3. [x] **Preset Browser Adaptive Column Widths & Tree Alignment ([#166](https://github.com/el-j/encoderCraft/issues/166)):**
   - Implemented `PresetColumnWidths::compute` dynamically allocating column widths to prevent horizontal blowout when sidebar is docked at compact widths (~300 px).
   - Embedded tree hierarchy indentations inside the Name column cell, guaranteeing that all downstream columns (Format, Frame Size, Frame Rate, Target Rate) align vertically across root, category, and preset rows.
   - Text truncation on all preset table cells.
4. [x] **Adobe Reference Neutral Greys for Medium Dark Theme & Test Config Isolation ([#167](https://github.com/el-j/encoderCraft/issues/167)):**
   - Calibrated `Tokens::medium_dark()` with authentic Adobe Media Encoder measured neutral grey panels (`#2d2d2d` / `#282828` / `#242424`).
   - Bulletproof theme string parser falling back safely to `MediumDark` on unknown or legacy config values.
   - Validated test suite configuration isolation ensuring zero mutation of real user preferences.

---

### Milestone 37: Advanced Transforms, craft-libs Integration & Industry-Grade E2E Suite
**Objective:** Extend video/audio transform pipeline (flip, deinterlace, par conform, lip-sync delay offset), author comprehensive architecture & craft-libs audit, and deploy exhaustive industry-grade E2E integration test suite. Tracked under Milestone [M37 - Advanced Transforms, craft-libs Integration & Industry-Grade E2E Suite](https://github.com/el-j/encoderCraft/milestone/15).

#### Deliverables & Sub-Tasks:
1. [x] **Advanced Video Transforms: Flip, Deinterlace & Pixel Aspect Ratio Conform ([#171](https://github.com/el-j/encoderCraft/issues/171)):**
   - Added `FlipMode` (`None`, `Horizontal`, `Vertical`, `Both`), `DeinterlaceMode` (`None`, `TopFieldFirst`, `BottomFieldFirst`, `Bob`), and `PixelAspectRatioConform` (`Source`, `Square`, `Custom`) to `encodercraft-core`.
   - Implemented `flip` and `deinterlace` in `encodercraft-pipeline` with packed pixel field interpolation and row/column reversal.
   - Added interactive dropdown controls in the Video tab of `InspectorDialog`.
2. [x] **Audio Lip-Sync Delay Offset Compensation ([#172](https://github.com/el-j/encoderCraft/issues/172)):**
   - Added `delay_ms: i32` to `AudioEncodeSettings`.
   - Implemented `apply_audio_delay` in `encodercraft-audio-dsp` with sample-exact silence prepending for positive delays and sample-draining for negative advances.
   - Added interactive audio delay drag value selector in the Audio tab of `InspectorDialog`.
3. [x] **Full Architecture, UI Design & craft-libs Integration Review ([#173](https://github.com/el-j/encoderCraft/issues/173)):**
   - Authored `docs/architecture-and-parity-audit.md` comparing encoderCraft against Adobe Media Encoder 2026.
   - Evaluated upstream `craft-libs` crates (`craft-media`, `craft-ui`, `craft-window`, `craft-menu`, `craft-keymap`, `craft-cms`, `craft-text`, `craft-crw`, `craft-jpeg`, `craft-pdf`) for unified integration.
   - Documented transform execution order and numeric precision requirements.
4. [x] **Exhaustive Industry-Grade End-to-End Integration Test Suite ([#174](https://github.com/el-j/encoderCraft/issues/174)):**
   - Created `crates/engine/tests/it/industry_e2e.rs` covering video transforms matrix, audio lip-sync delay offset and surround matrix routing, batch queue multi-target lifecycle and journal persistence, watch folder automation with settle-delay quiescence probing, and TCP IPC daemon dispatch.

---

### Milestone 38: Queue Batch Multi-Selection, UI ID Clash Fixes, In/Out Trimming & Audio Metadata
**Objective:** Deliver production-ready UX enhancements resolving UI scroll and widget ID clashes, enabling multi-selection batch format/preset propagation, unconstrained multi-file picking and recursive folder ingestion, media-kind context-aware format choices and visual essence chips, In/Out point trimming synchronization, granular GPU/CPU hardware rendering preferences, and audio metadata tagging. Tracked under Milestone [M38 - Queue Batch Multi-Selection, UI ID Clash Fixes, In/Out Trimming & Audio Metadata](https://github.com/el-j/encoderCraft/milestone/16).

#### Deliverables & Sub-Tasks:
1. [x] **UI ID Clash Resolution & Preset Browser Horizontal Overflow Fix ([#176](https://github.com/el-j/encoderCraft/issues/176)):**
   - Eliminated egui ID clashes (ID 8457 and 5517) across Media Browser navigation sidebars and Preset Browser table rows by applying explicit `id_salt` and `ui.push_id` scopes.
   - Enclosed preset table header within the two-dimensional `ScrollArea` container, preventing horizontal blowout and scroll misalignment.
2. [x] **Multi-Item Queue Selection Batch Updates & Inline Dropdown Events ([#177](https://github.com/el-j/encoderCraft/issues/177)):**
   - Enabled simultaneous batch format and preset switching across all highlighted queue items when any item in the selection is updated.
   - Fixed inline dropdown change event handling by evaluating inner selection state changes rather than relying on outer ComboBox response.
3. [x] **Native Multi-File Selection & Recursive Folder Queue Addition ([#178](https://github.com/el-j/encoderCraft/issues/178)):**
   - Removed restrictive file extension filters from OS file pickers, enabling native Shift/Command range and disjoint multi-selection.
   - Implemented recursive directory scanning (`add_folder_recursive`) and added `AppCommand::AddFolder` ("Add Folder to Queue...").
4. [x] **Context-Aware Format Filtering & Essence Visual Badges ([#179](https://github.com/el-j/encoderCraft/issues/179)):**
   - Dynamically filtered inline format dropdowns by media stream kind (e.g. audio-only streams only expose audio formats).
   - Added color-coded chips (`[VID]`, `[AUD]`, `[IMG]`, `[DOC]`, `[3D]`, `[SEQ]`) next to source filenames in the Queue table.
5. [x] **In/Out Point Trimming in Inspector & Preview Panel ([#180](https://github.com/el-j/encoderCraft/issues/180)):**
   - Implemented "Set In", "Set Out", and "Reset Range" buttons in the Inspector preview section with live timecode/frame range labels.
   - Synchronized Preview Monitor transport controls and keyboard shortcuts (`I`, `O`) directly to the active queue job's trim range.
6. [x] **Granular Rendering Preferences & Audio Metadata Tag Editor ([#181](https://github.com/el-j/encoderCraft/issues/181)):**
   - Added GPU/CPU renderer selection, worker concurrency slider (1..=16), and GPU VRAM budget controls in Preferences dialog.
   - Extended `XmpMetadata` with Title, Artist, Album, Track Number, Year, and Genre tags with interactive editing in the Inspector Metadata tab.

---

### Milestone 39: Ecosystem Codec Harvest: Audio, Cinema, GPU, 3D & Publications
**Objective:** Harvest existing pure-Rust codecs from sibling ArtCraft repositories (`soundcraft`, `photocraft`, `texturecraft`, `designcraft`, `effectcraft`, `craft-libs`) to replace fallback stubs, eliminate external tool requirements, and complete universal multi-media conversion. Tracked under Milestone [M39 - Ecosystem Codec Harvest: Audio, Cinema, GPU, 3D & Publications](https://github.com/el-j/encoderCraft/milestone/17).

#### Deliverables & Sub-Tasks:
1. [x] **Pure-Rust MP3 & Ogg Vorbis Native Encoders ([#183](https://github.com/el-j/encoderCraft/issues/183)):**
   - Replace FLAC-fallback stubs for `ContainerType::Mp3` and `ContainerType::OggAudio` in `crates/pipeline/src/pipeline.rs`.
   - Implement pure-Rust MPEG-1 Layer 3 encoder with ID3v2 metadata header injection.
   - Implement pure-Rust Ogg Vorbis audio encoder writing standards-compliant `.ogg` bitstreams with Vorbis comment tags.
2. [x] **Apple Core Audio Format (.caf) & Standalone Ogg Opus (.opus) ([#184](https://github.com/el-j/encoderCraft/issues/184)):**
   - Integrate 64-bit Apple Core Audio Format (`.caf`) writer from `soundcraft-audio-io` supporting arbitrary file sizes and up to 64 surround audio channels.
   - Implement standalone RFC 7845 `.opus` container multiplexing with OpusHead and OpusTags header packets.
3. [x] **GPU DirectDraw Surface (DDS), SMPTE DPX & JPEG XL ([#185](https://github.com/el-j/encoderCraft/issues/185)):**
   - Integrate `photocraft-codecs` DDS block compression encoder (BC1 through BC7, BC6H HDR).
   - Integrate 10/12/16-bit SMPTE 268M DPX film scans with timecode headers.
   - Integrate JPEG XL (`.jxl`) next-generation image compression with VarDCT and Modular modes.
4. [x] **Deep OpenEXR, Radiance HDR, DICOM & FITS ([#186](https://github.com/el-j/encoderCraft/issues/186)):**
   - Connect `photocraft-codecs` Deep EXR with Cryptomatte ID channels.
   - Add Radiance HDR (`.hdr` / `.pic`) RGBE environment maps and image-based lighting.
   - Add medical DICOM (`.dcm`) and astronomical FITS (`.fits`) image parsing and writing.
5. [x] **Autodesk FBX, Alembic (.abc) & Collada (.dae) 3D Interchange ([#187](https://github.com/el-j/encoderCraft/issues/187)):**
   - Integrate `texturecraft-formats` for Autodesk FBX binary and ASCII mesh geometries.
   - Integrate Alembic Ogawa animation caches and Collada DAE asset interchange.
   - Support binary Universal Scene Description (`.usdc`) and 3D Gaussian Splats (`.splat`).
6. [x] **EPUB 3 Publications, PowerPoint PPTX & Lottie Animations ([#188](https://github.com/el-j/encoderCraft/issues/188)):**
   - Connect `designcraft-epub` for EPUB 3 reflowable and fixed-layout packages.
   - Connect `designcraft-pptx` for Microsoft PowerPoint slide deck generation.
   - Connect `effectcraft-lottie` for web vector animation JSON exports and Windows Metafile (`.wmf`).

---

### Milestone 40: Advanced Broadcast, Color & Delivery Paradigms (Novel Formats)
**Objective:** Extend `encoderCraft` into advanced color science, universal subtitle conversion, and broadcast transport streams. Tracked under Milestone [M40 - Advanced Broadcast, Color & Delivery Paradigms (Novel Formats)](https://github.com/el-j/encoderCraft/milestone/18).

#### Deliverables & Sub-Tasks:
1. [x] **3D Look-Up Table (LUT) Transcoding & Baking Engine ([#189](https://github.com/el-j/encoderCraft/issues/189)):**
   - Implement `encodercraft-color::lut` supporting `.cube`, `.3dl`, and `.look` tables with tetrahedral interpolation.
   - Expose LUT lattice resampling and baking in the Inspector Effects tab and CLI.
2. [x] **Universal Subtitle & Closed Caption Transcoding Matrix ([#190](https://github.com/el-j/encoderCraft/issues/190)):**
   - Implement bidirectional subtitle transcoding matrix across SubRip (`.srt`), WebVTT (`.vtt`), Scenarist (`.scc`), SMPTE-TT / IMSC1 (`.ttml`), and SubStation Alpha (`.ass` / `.ssa`).
   - Support framerate retiming, timecode shifting, and sidecar / burn-in export.
3. [x] **Broadcast MPEG-TS Multiplexing & Apple Spatial Video (MV-HEVC) ([#191](https://github.com/el-j/encoderCraft/issues/191)):**
   - Clean-room 188-byte MPEG-TS transport stream packetizer (`.ts` / `.m2ts`) with PAT/PMT and PCR timestamp alignment.
   - Apple Spatial Video stereoscopic Multi-View HEVC (MV-HEVC) metadata signaling in ISO BMFF containers.

---

### Milestone 41: Production Workflow, UI/UX Polish & Adobe Media Encoder Parity Fixes
**Objective:** Resolve the 11 core UI/UX and workflow defects identified during real-world user QA: multi-selection batch format/preset changes, domain-filtered format dropdowns, egui ID clash elimination, Shift/Cmd multi-selection in Media Browser, recursive folder queueing, format dropdown change persistence, Set In/Set Out trim synchronization, granular GPU/CPU & concurrency preferences, official audio metadata lookup, visual media type badges, and preset browser layout bounds. Tracked under Milestone [M41 - Production Workflow, UI/UX Polish & Adobe Media Encoder Parity Fixes](https://github.com/el-j/encoderCraft/milestone/19).

#### Deliverables & Sub-Tasks:
1. [x] **Multi-Selection Batch Format & Preset Switching ([#192](https://github.com/el-j/encoderCraft/issues/192)):**
   - When multiple jobs are selected in the queue, changing format or preset updates all selected items simultaneously with matched default presets and output extensions.
2. [x] **Domain-Filtered Format Options ([#193](https://github.com/el-j/encoderCraft/issues/193)):**
   - Restrict format dropdowns strictly to candidate containers valid for the source media stream kind (no image/video options on audio sources).
3. [x] **Eliminate egui ID Clashes Across Panels & ScrollAreas ([#194](https://github.com/el-j/encoderCraft/issues/194)):**
   - Wrap each dock panel in `ui.push_id(*panel, ...)` inside `EncoderDockContent::body` and assign unique explicit `id_salt` to all scroll areas and comboboxes.
4. [x] **Shift+Click & Cmd+Click Multi-Selection in Media Browser ([#195](https://github.com/el-j/encoderCraft/issues/195)):**
   - Implement multi-file selection with range select (Shift) and toggle select (Cmd/Ctrl) in Media Browser list and thumbnail views.
5. [x] **Recursive Folder Ingestion & Batch Queueing ([#196](https://github.com/el-j/encoderCraft/issues/196)):**
   - Support adding folders directly to the queue with recursive traversal and automatic media stream classification.
6. [x] **Inline Format Dropdown Application & Instant UI Repaint ([#197](https://github.com/el-j/encoderCraft/issues/197)):**
   - Ensure inline format selection mutates job specs reliably and requests immediate frame repaint.
7. [x] **Set In / Set Out Range Synchronization ([#198](https://github.com/el-j/encoderCraft/issues/198)):**
   - Synchronize In/Out trim markers across Preview panel, Inspector modal, and pipeline transcoding engine for both video and audio.
8. [x] **Granular AME-Parity Preferences ([#199](https://github.com/el-j/encoderCraft/issues/199)):**
   - Add tabbed Preferences dialog with granular GPU acceleration, CPU worker concurrency, memory quotas, and watch folder timing.
9. [x] **Official Audio Metadata Lookup & Editor ([#200](https://github.com/el-j/encoderCraft/issues/200)):**
   - Full audio metadata editor for ID3/Vorbis/RIFF tags with automated lookup from official sources (MusicBrainz/ISRC).
10. [x] **Distinctive Visual Media Kind Badges & Icons ([#201](https://github.com/el-j/encoderCraft/issues/201)):**
    - Render color-coded essence chips and distinctive icons (VID, AUD, IMG, DOC, 3D, SEQ) in the Queue Source column.
11. [x] **Preset Browser Layout Bounds & Scrolling Overflow Fix ([#202](https://github.com/el-j/encoderCraft/issues/202)):**
    - Keep table header fixed outside vertical scroll area and bound scrolling within available height without dock pane overflow.

### Milestone 45: Queue Duplication, Collision Safety & Real Multi-Domain Conversions

**Objective:** Implement collision-safe queue job/target duplication with auto-incrementing suffixes, visible duplicate destination warning alerts and auto-rename actions; replace all document and spatial placeholder pipelines with real OpenXML DOCX reading/writing, multi-page PDF/X-4 rendering, Markdown/HTML5 generation, ASCII/Binary STL auto-detection, and ISO 10303 STEP CAD ingestion; display In/Out trim points and trimmed lengths in queue rows and add table header column configuration; expand factory presets with universal document and 3D publishing targets.

Tracked under GitHub Milestone 45.

#### Deliverables & Sub-Tasks:
1. [x] **Queue Duplication Auto-Increment & Collision Detection ([#228](https://github.com/el-j/encoderCraft/issues/228)):**
   - Automatically increment destination file stems with numeric counters (`_1`, `_2`) on job and target duplication.
   - Detect conflicting active destinations across jobs, surface prominent toolbar warning alerts and row badges, and provide one-click "Auto-Rename Collisions" tool.
2. [x] **Real DOCX OpenXML Reader & Multi-Page PDF Pipeline ([#229](https://github.com/el-j/encoderCraft/issues/229)):**
   - Implemented real OpenXML DOCX ingestion via ZIP extraction, paragraph/run parsing, and text flow into `DocumentCanvas`.
   - Real multi-page PDF/X-4 rendering, DOCX OpenXML re-generation, and Markdown/HTML5 export without any stub, empty, or placeholder code.
3. [x] **3D STL (ASCII & Binary) and ISO 10303 STEP CAD Ingestion ([#225](https://github.com/el-j/encoderCraft/issues/225)):**
   - Auto-detect ASCII and Binary STL triangle meshes; parse and serialize ISO 10303-21 STEP CAD geometry.
   - Integrate with 3D transcode pipeline for GLB, USDZ, OBJ, and STEP format exchange.
4. [x] **Universal Document & Publishing Factory Presets ([#226](https://github.com/el-j/encoderCraft/issues/226)):**
   - Added core container types `Step`, `Markdown`, `Html` to `ContainerType` and conversion target matrices.
   - Added built-in presets: DOCX to PDF/X-4, DOCX to Markdown, DOCX to Clean HTML5, Markdown to Universal PDF, and ISO 10303 STEP CAD Mesh.
5. [x] **Queue In/Out Display, Trimmed Length & Table Header Column Picker ([#224](https://github.com/el-j/encoderCraft/issues/224)):**
   - Display In/Out timecodes, frame ranges, and active trimmed durations in queue rows with distinct `✂ <range>` chips.
   - Surface target page ranges for document jobs (`Pages 1–5`).
   - Add header column picker menu (`⚙ Columns ▾`) and right-click context menu on all table header cells.
   - Skip layout allocation for hidden columns (`width <= 0.0`).

---

### Milestone 42: Media Browser File Operations, Resizable Columns & Rich Thumbnail Previews
**Objective:** Enhance the Media Browser with production desktop file management (rename, new folder, move), interactive resizable table columns, strictly left-aligned filenames in list view, table header column chooser, and rich thumbnail cards with folder visuals, media previews, audio waveforms, and corner format badges. Tracked under Milestone [M42 - Media Browser File Operations, Resizable Columns & Rich Thumbnail Previews](https://github.com/el-j/encoderCraft/milestone/20).

#### Deliverables & Sub-Tasks:
1. [x] **File & Folder Operations in Media Browser ([#216](https://github.com/el-j/encoderCraft/issues/216)):**
   - Context menus and keyboard shortcuts for renaming files and folders (`Cmd+R` / Enter).
   - "New Folder" creation action (`Cmd+Shift+N` / toolbar button).
   - Move files and folders via drag-and-drop or clipboard cut/paste.
2. [x] **Resizable Columns, Left-Aligned Names & Header Column Picker ([#217](https://github.com/el-j/encoderCraft/issues/217)):**
   - Column boundary drag handles with min/max bounds for responsive resizing.
   - Left-aligned filenames in list view table.
   - Right-click column show/hide selector: Name, Type, Size, Date Modified, Date Created, Duration, Codec, Bitrate.
3. [x] **Rich Thumbnail View with Folder Cards & Format Badges ([#218](https://github.com/el-j/encoderCraft/issues/218)):**
   - Dedicated folder card geometry and icons with child counters.
   - Cached thumbnail textures for video and still image formats.
   - Waveform/audio visualizer for audio files.
   - Small format badge pill in the bottom-right corner of each thumbnail card.

---

### Milestone 43: Desktop Shell, Window Behavior & Settings Parity
**Objective:** Fix desktop window maximization on titlebar double-click, eliminate Preset Browser overscroll/detached popup clipping, make Settings dialog resizable in height, filter options by active hardware, and ensure atomic journal parent directories exist. Tracked under Milestone [M43 - Desktop Shell, Window Behavior & Settings Parity](https://github.com/el-j/encoderCraft/milestone/21).

#### Deliverables & Sub-Tasks:
1. [x] **Preset Browser Overscroll & Detached Item Popup Fix ([#219](https://github.com/el-j/encoderCraft/issues/219)):**
   - Clip preset rows strictly within dock pane boundaries and eliminate floating items over the toolbar and Media Browser.
2. [x] **Resizable Settings Window Height & Hardware-Relevant Filtering ([#220](https://github.com/el-j/encoderCraft/issues/220)):**
   - Enable vertical/horizontal resizing for the Settings modal dialog.
   - Filter hardware accelerators based on host discovery (`available_renderers()`).
3. [x] **Automatic Parent Directory Creation on State Journal Commit ([#221](https://github.com/el-j/encoderCraft/issues/221)):**
   - Ensure parent directory exists before atomic rename in `encodercraft-engine` state journaling.
4. [x] **Window Maximize / Restore Toggle on Title Bar Double-Click ([#222](https://github.com/el-j/encoderCraft/issues/222)):**
   - Double-clicking empty areas of the custom header bar toggles window maximize and restore across desktop platforms.

---

### Milestone 44: Universal Preview Engine for All Media Domains
**Objective:** Expand Preview panel to display and play all ArtCraft media domains: paginated documents, vector graphics, interactive 3D spatial viewports, and audio waveforms with playback transport. Tracked under Milestone [M44 - Universal Preview Engine for All Media Domains](https://github.com/el-j/encoderCraft/milestone/22).

#### Deliverables & Sub-Tasks:
1. [x] **Universal Preview for Documents, Vector Graphics, 3D & Audio ([#223](https://github.com/el-j/encoderCraft/issues/223)):**
   - Document preview: DOCX, PDF, IDML, text, Markdown.
   - Vector preview: SVG, EPS, WMF with zoom and pan.
   - 3D spatial preview: interactive orbit/pan/zoom viewport for STL, OBJ, GLB, USDZ.
   - Audio preview: waveform scrubber with audio playback and timecode.

---

### Milestone 45: Queue In/Out Display, Table Customization & 3D/Document Presets
**Objective:** Display In/Out trim markers and trimmed duration directly in queue rows, provide right-click table header column toggles, audit 3D mesh conversions and add STEP/STP CAD ingestion, and add one-click document/publishing presets. Tracked under Milestone [M45 - Queue In/Out Display, Table Customization & 3D/Document Presets](https://github.com/el-j/encoderCraft/milestone/23).

#### Deliverables & Sub-Tasks:
1. [x] **Queue In/Out Point & Trimmed Duration Display ([#224](https://github.com/el-j/encoderCraft/issues/224)):**
   - Display In/Out timecodes and active trimmed duration in queue items.
   - Right-click column show/hide selector on queue table header.
2. [x] **3D Conversion Pipeline Audit & STEP/STP CAD Ingestion ([#225](https://github.com/el-j/encoderCraft/issues/225)):**
   - Ensure robust conversion across STL, OBJ, GLB, and USDZ.
   - Ingest ISO 10303 STEP/STP CAD solids and tessellate to standard 3D meshes.
3. [x] **Document & Publishing Conversion Presets ([#226](https://github.com/el-j/encoderCraft/issues/226)):**
   - Factory presets for DOCX to Markdown, DOCX to HTML5, PDF to PNG sequence, Markdown to PDF, and Document to EPUB 3.

---

### Milestone 46: User-Installable Codec Providers

**Objective:** Let users add compatible codec implementations that are not compiled into an encoderCraft release, through an explicitly enabled, versioned, out-of-process provider interface. This is a planned follow-on to the active M42–M45 scope; the GitHub M39–M41 milestones remain open administratively even though this repository documents them as complete. It does not imply that runtime plugins exist today. See the [complete M46 planning proposal](./codec-plugin-system-plan.md) for architecture, threat model, task detail, exclusions, risks, and completion gates.

Tracked under GitHub [M46 — User-Installable Codec Providers](https://github.com/el-j/encoderCraft/milestone/24).

#### Deliverables & Sub-Tasks:
1. [x] **M46.1: Approve the Provider Boundary and Threat Model ([#251](https://github.com/el-j/encoderCraft/issues/251))** — Record the API, transport, compatibility, trust UX, and persisted-job decisions in an ADR (`docs/adr-0002-codec-provider-system.md`).
2. [x] **M46.2: Define and Validate the Provider Manifest ([#252](https://github.com/el-j/encoderCraft/issues/252))** — Specify bounded, versioned metadata, capabilities, parameter schemas, license fields, discovery rules, and per-user installation (`crates/core/src/provider.rs`).
3. [x] **M46.3: Add Runtime Capability Registry and Deterministic Selection ([#253](https://github.com/el-j/encoderCraft/issues/253))** — Combine runtime descriptors with built-ins without changing existing built-in selection or permitting silent shadowing (`crates/engine/src/provider/registry.rs`).
4. [x] **M46.4: Specify Worker Protocol and Provider Conformance Harness ([#254](https://github.com/el-j/encoderCraft/issues/254))** — Define versioned control/media transport, bounded streaming, backpressure, timestamps, cancellation, and conformance tests (`crates/engine/src/provider/protocol.rs`, `crates/engine/src/provider/harness.rs`).
5. [x] **M46.5: Implement Worker Supervision and Failure Handling ([#255](https://github.com/el-j/encoderCraft/issues/255))** — Supervise enabled providers, enforce bounded resources and timeouts, surface typed errors, and recover cleanly from worker failure (`crates/engine/src/provider/worker.rs`).
6. [x] **M46.6: Integrate One External Video Encoder End to End ([#256](https://github.com/el-j/encoderCraft/issues/256))** — Prove frame-to-packet provider operation through an existing compatible muxer with regression and conformance fixtures (`crates/pipeline/src/pipeline.rs`, `crates/engine/src/queue.rs`).
7. [x] **M46.7: Extend the Contract to Audio and Decoding ([#257](https://github.com/el-j/encoderCraft/issues/257))** — Add independently declared audio encode and video/audio decode operations with explicit format and timestamp contracts (`crates/engine/src/provider/adapter.rs`, `crates/engine/src/provider/registry.rs`).
8. [x] **M46.8: Expose Provider Management Through Commands, CLI, and GUI ([#258](https://github.com/el-j/encoderCraft/issues/258))** — Add review/inspect/test/enable/disable/remove workflows using the normal `CommandSpec` surface, headless CLI subcommands, and Preferences GUI tab (`crates/engine/src/cmd/mod.rs`, `apps/encodercraft-cli/src/main.rs`, `crates/ui-egui/src/prefs_dialog.rs`).
9. [x] **M46.9: Complete Conformance, Packaging, and Operator Documentation ([#259](https://github.com/el-j/encoderCraft/issues/259))** — Verify GUI/headless behavior, cross-platform packaging, queue recovery, and user/provider-author documentation (`docs/codec-provider-system.md`, `crates/engine/tests/it/test_provider_lifecycle.rs`).

**Completion Gate:** A user can install a compatible local provider absent from the release, explicitly review and enable it, select its declared codec operation through the normal GUI or CLI path, and encode through a compatible existing muxer. Invalid, incompatible, oversized, cancelled, or crashed provider operations must return clear errors without crashing the app, hanging, exhausting unbounded memory, corrupting the journal, or changing the built-in path.

---

### Milestone 47: Export Settings Parity: Audio Configuration, Stream Toggles, Cropping & Multi-Format Controls

**Objective:** Achieve complete parity with Adobe Media Encoder 2026 for export settings: master `[x] Export Video` and `[x] Export Audio` stream toggles, true pre-scaling source raster cropping, interactive on-monitor crop tool with aspect constraint presets, interactive persistent audio parameter controls, multi-format audio-only pipeline execution (MP4/M4A/MKV/WebM), still image quality, advanced video rate controls, and queue/inspector synchronization.

Tracked under GitHub [M47 — Export Settings Parity: Audio Configuration, Stream Toggles, Cropping & Multi-Format Controls](https://github.com/el-j/encoderCraft/milestone/25) addressing issues [#260](https://github.com/el-j/encoderCraft/issues/260) and [#265](https://github.com/el-j/encoderCraft/issues/265)–[#271](https://github.com/el-j/encoderCraft/issues/271).

#### Deliverables & Sub-Tasks:
1. [x] **M47.1: Master Stream Export Toggles ([#265](https://github.com/el-j/encoderCraft/issues/265))** — Added `export_video` and `export_audio` master stream checkboxes to `OutputTarget`, enforced stream gating in pipeline execution (`is_video_enabled()`, `is_audio_enabled()`), and dynamically filtered inspector tabs (`Video` hidden when video disabled; `Audio` and `Loudness` hidden when audio disabled).
2. [x] **M47.2: Pre-Scale Source Raster Cropping ([#266](https://github.com/el-j/encoderCraft/issues/266))** — Implemented true subregion raster cropping in `FrameScaler` (`scale_cropped` and `scale_cropped_into`) prior to scaling and letterboxing/pillarboxing, replacing obsolete margin painting.
3. [x] **M47.3: Interactive Preview Monitor Crop Tool ([#267](https://github.com/el-j/encoderCraft/issues/267))** — Added interactive `✂ Crop Tool` toggle in preview monitor, with rule-of-thirds grid lines, translucent mask outside crop box, corner drag handles, and aspect constraint presets (`1:1`, `4:3`, `16:9`, `9:16`, `2.39:1`, `Custom`).
4. [x] **M47.4: Dynamic Interactive Audio Parameters & Persistence ([#268](https://github.com/el-j/encoderCraft/issues/268))** — Replaced static audio text with interactive dropdowns for codec selection (container capability filtered), sample rate (44.1k to 192k), channel layout (Mono to 7.1), lossy bitrate (64-512 kbps), bit depth (16, 24, 32-bit float), lip-sync delay, and format-specific options (BWF BEXT, RF64, FLAC compression, Joint Stereo).
5. [x] **M47.5: Multi-Format Audio-Only Pipeline Support ([#269](https://github.com/el-j/encoderCraft/issues/269))** — Implemented `execute_audio_mp4` and `execute_audio_mkv` to support direct audio-only stream extraction into MP4/M4A and MKV/WebM containers from video, audio, and DAW project sources.
6. [x] **M47.6: Still Image & Advanced Video Rate Controls ([#270](https://github.com/el-j/encoderCraft/issues/270))** — Added still image quality slider (1-100) for JPEG/WebP/JXL, keyframe interval (GOP) drag value, consecutive B-frames, codec profile dropdown, and pixel format depth options.
7. [x] **M47.7: Queue & Preset Synchronization ([#271](https://github.com/el-j/encoderCraft/issues/271))** — Ensured bidirectional synchronization of stream capabilities (`export_video`, `export_audio`), presets, and audio settings when modifying containers across the queue panel and inspector.

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 48: Universal Media Conversion Integrity, Real Codec Conformance & Desktop Shell Polish
Tracked under Milestone [M48 - Universal Media Conversion Integrity, Real Codec Conformance & Desktop Shell Polish](https://github.com/el-j/encoderCraft/milestone/26) addressing issues [#275](https://github.com/el-j/encoderCraft/issues/275)–[#281](https://github.com/el-j/encoderCraft/issues/281).

#### Objective & Context
Guarantee that every transcode target across video, audio, image, CAD, and document domains produces genuine, high-fidelity file output on disk with zero placeholder or stub code. Fix desktop shell usability issues including preset browser overscroll detachment, media browser column divider alignment, and double-click window maximize/restore.

#### Deliverables & Sub-Tasks:
1. [x] **M48.1: Robust DOCX Ingestion & Guaranteed PDF/X-4 Output ([#275](https://github.com/el-j/encoderCraft/issues/275))** — Updated DOCX importer to treat non-fatal formatting warnings from `designcraft_textimport` as informational notes, and added direct OpenXML fallback parsing from `word/document.xml`, guaranteeing real multi-page PDF/X-4, Markdown, and HTML conversions.
2. [x] **M48.2: Real Zip-Package Content Extraction (EPUB & PPTX) ([#276](https://github.com/el-j/encoderCraft/issues/276))** — Replaced stub text placeholders in `from_epub_bytes` and `from_pptx_bytes` with genuine content extraction from EPUB chapter HTML files and PowerPoint slide XML paragraphs (`<a:p>` / `<a:t>`), plus added `list_zip_entries` helper.
3. [x] **M48.3: Queue Duplication Counter & Overwrite Collision Protection ([#277](https://github.com/el-j/encoderCraft/issues/277))** — Added automatic numeric suffix increments (`_1`, `_2`) when duplicating jobs or output targets, destination collision warning banners in queue panel, and one-click auto-renaming.
4. [x] **M48.4: Preset Browser Overscroll & Dock Boundary Constraining ([#278](https://github.com/el-j/encoderCraft/issues/278))** — Fixed floating/detached buttons during overscrolling by enforcing `ui.set_clip_rect` and row visibility culling (`ui.is_rect_visible`).
5. [x] **M48.5: Media Browser Polish: Left-Aligned Filenames & Resizable Headers ([#279](https://github.com/el-j/encoderCraft/issues/279))** — Synchronized `cols.name` with `settings.name`, drew visual column divider lines, and strictly left-aligned filename cells in list view.
6. [x] **M48.6: Window Maximize / Restore on Header Double-Click ([#280](https://github.com/el-j/encoderCraft/issues/280))** — Protected egui's double-click pointer state in `titlebar::drag_area` so double-clicking anywhere on the top menu bar or header bar toggles window maximize and restore across desktop platforms.
7. [x] **M48.7: Upstream craft-libs Codec Ecosystem Expansion & End-to-End Tests ([#281](https://github.com/el-j/encoderCraft/issues/281))** — Eliminated dummy fallback projects in motion and timeline project executors in favor of typed errors, added comprehensive integration tests for DOCX, EPUB, and PPTX conversions in `presets_conformance.rs`.

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 49: v0.1.0 First Stable Release Readiness & Final Gap Closure
Tracked under Milestone [M49 - v0.1.0 First Stable Release Readiness & Final Gap Closure](https://github.com/el-j/encoderCraft/milestone/27) addressing issues [#1](https://github.com/el-j/encoderCraft/issues/1) and [#283](https://github.com/el-j/encoderCraft/issues/283)–[#286](https://github.com/el-j/encoderCraft/issues/286).

#### Objective & Context
Achieve full completion of all remaining release blockers for the v0.1.0 First Stable Release. Implement sibling application job ingestion and headless project rendering listener (Unix socket and TCP daemon), preview monitor real-time audio controls with mute/unmute and volume slider, bump workspace to 0.1.0 stable, refresh all documentation and project parity matrices, and pass full multi-platform release verification.

#### Deliverables & Sub-Tasks:
1. [x] **M49.1: Sibling App Job Ingestion Listener & Headless Rendering ([#1](https://github.com/el-j/encoderCraft/issues/1))** — Production Unix domain socket and TCP daemon endpoints for seamless zero-copy batch job submission from FilmCraft, EffectCraft, SoundCraft, DesignCraft, and CadCraft.
2. [x] **M49.2: Synchronized Preview Monitor Audio Controls ([#283](https://github.com/el-j/encoderCraft/issues/283))** — Integrated real-time volume slider (0.0 to 1.0) and instant mute/unmute toggle in the preview monitor transport toolbar.
3. [x] **M49.3: Workspace Version Bump to 0.1.0 Stable & Release Packaging Verification ([#284](https://github.com/el-j/encoderCraft/issues/284))** — Promoted entire workspace to official 0.1.0 stable release and verified package build metadata and smoke test harnesses.
4. [x] **M49.4: Parity Documentation Refresh & Cross-Repository Project Linking ([#285](https://github.com/el-j/encoderCraft/issues/285))** — Complete refresh of README, ROADMAP, target app parity, and implementation milestones.
5. [x] **M49.5: Multi-Platform Release Smoke & Zero-Panic Stress Verification Gate ([#286](https://github.com/el-j/encoderCraft/issues/286))** — Full clean-room audit, xtask CI validation (>300 tests passed, strict layering, clippy clean).

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 50: Production Blackbox Codec Matrix, Column Drag Ergonomics & Ingestion Integrity
Tracked under Milestone [M50 - Production Blackbox Codec Matrix, Column Drag Ergonomics & Ingestion Integrity](https://github.com/el-j/encoderCraft/milestone/28) addressing issues [#300](https://github.com/el-j/encoderCraft/issues/300)–[#304](https://github.com/el-j/encoderCraft/issues/304).

#### Objective & Context
Guarantee rock-solid media transcoding and desktop ergonomics by delivering resizable column divider handles across Queue and Preset panels, left-aligned preset names, visual monitor preview for still images and multi-page PDFs, synchronized container presets, and a comprehensive end-to-end blackbox codec-to-codec conversion matrix test suite covering video, audio, document, vector, still image, and 3D spatial domains.

#### Deliverables & Sub-Tasks:
1. [x] **M50.1: Draggable resizable column divider handles in Queue Window ([#300](https://github.com/el-j/encoderCraft/issues/300))** — Implemented `QueueColumnSettings` in `queue_panel.rs` with interactive right-edge drag dividers, `egui::CursorIcon::ResizeColumn` cursor feedback, visual hover indicators, and custom width clamping.
2. [x] **M50.2: Draggable column dividers and left-aligned preset names in Preset Browser ([#301](https://github.com/el-j/encoderCraft/issues/301))** — Added resizable column headers via `render_resizable_preset_header` in `preset_browser.rs` and converted centered buttons into left-to-right aligned layouts matching standard desktop design guidelines.
3. [x] **M50.3: Robust visual preview rendering for still images and multi-page PDFs ([#302](https://github.com/el-j/encoderCraft/issues/302))** — Integrated `render_pdf_page_to_rgba` and `pdf_page_count` in `preview_panel.rs`, caching GPU textures per page with interactive scrubbing, egui repaint requests, and aspect-correct display.
4. [x] **M50.4: Preset selection container & file extension synchronization with PDF multi-format rasterization ([#303](https://github.com/el-j/encoderCraft/issues/303))** — Added `apply_preset_to_output_target` to automatically synchronize target container, video/audio export toggles, bitrate, and output path extension upon preset selection; routed all still image containers (JPEG, PNG, TIFF, WebP, BMP, OpenEXR, etc.) through the universal PDF renderer when ingesting PDF documents.
5. [x] **M50.5: Comprehensive blackbox codec-to-codec conversion matrix test suite ([#304](https://github.com/el-j/encoderCraft/issues/304))** — Created synthetic blackbox test suite in `tests/it/test_blackbox_codec_matrix.rs` verifying video-to-video (MP4 -> ProRes MOV, WebM VP9), audio-to-audio (WAV -> MP3, FLAC, AIFF, OGG, CAF, Opus), PDF-to-images/markdown, vector graphics (SVG -> EPS, VectorCraft), still image conversion (PNG -> JPEG, WebP, TIFF, BMP), and 3D spatial mesh conversion (STL -> GLB, OBJ, PLY).

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 51: Universal Format Presets, Complete Preview Monitor Coverage & Upstream Codec Parity
Tracked under Milestone [M51 - Universal Format Presets, Complete Preview Monitor Coverage & Upstream Codec Parity](https://github.com/el-j/encoderCraft/milestone/29) addressing issues [#307](https://github.com/el-j/encoderCraft/issues/307)–[#311](https://github.com/el-j/encoderCraft/issues/311).

#### Objective & Context
Achieve 100% conversion and preview completeness for all 62 `ContainerType` formats supported by EncoderCraft. Implement default factory presets in the Preset Browser for all remaining container formats (MKV, WebM, GIF, CAF, Opus, DPX, JXL, DDS, DICOM, FITS, EPS, AI, Lottie, USDC, FBX, Alembic, Collada, Splat, PPTX, DOCX, HTML, IDML, PSD, PSB, DXF, DWG, HPGL, and ArtCraft native formats); implement universal visual previews in the monitor for CAD technical blueprints, layered graphics, and multi-page documents; and verify all conversions through end-to-end blackbox matrix tests.

#### Deliverables & Sub-Tasks:
1. [x] **M51.1: Universal Preset Expansion across all 62 container formats and media domains ([#307](https://github.com/el-j/encoderCraft/issues/307))** — Added factory presets for all container formats across video, audio, textures, vector, 3D spatial, prepress, layered graphics, CAD, and ArtCraft native containers (expanding to 73 system presets).
2. [x] **M51.2: Universal CAD & Technical Blueprint Preview Engine in Preview Monitor ([#308](https://github.com/el-j/encoderCraft/issues/308))** — Implemented universal media reader and stream synthesizer for CAD 2D blueprints (DXF, DWG, HPGL, CadCraft), rendering vector entities directly onto the preview monitor raster with pan/zoom.
3. [x] **M51.3: Layered Graphics (PSD/PSB/PhotoCraft) & Motion Project Preview in Monitor ([#309](https://github.com/el-j/encoderCraft/issues/309))** — Implemented composite RGBA raster rendering for PSD, PSB, and PhotoCraft via `LayeredImage`, enabling instant preview and transcodes into web still images and publication formats.
4. [x] **M51.4: High-Fidelity Multi-Page Document Page Previews (DOCX, PPTX, EPUB, Markdown) ([#310](https://github.com/el-j/encoderCraft/issues/310))** — Implemented multi-page document decoding and sequence extraction for PDF, DOCX, PPTX, EPUB, and Markdown, enabling page scrubbing and raster transcoding across all still formats (JPEG, PNG, TIFF, WebP).
5. [x] **M51.5: End-to-End Blackbox Codec Matrix Conformance for all newly added Presets ([#311](https://github.com/el-j/encoderCraft/issues/311))** — Verified with `test_universal_conversions_e2e.rs` and `test_user_interaction_suite.rs`, verifying end-to-end PDF -> JPEG/DOCX/MD/HTML, CAD -> PDF/SVG, Audio -> MP3/FLAC/OGG, Layered PSD -> PhotoCraft/PSB, Queue and Preset column resizing, left-aligned preset names, and UI action/toolbar buttons.

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 52: Upstream craft-libs Codec Consolidation & Advanced AME Parity
Tracked under Milestone [M52 - Upstream craft-libs Codec Consolidation & Advanced AME Parity](https://github.com/el-j/encoderCraft/milestone/30) addressing issues [#330](https://github.com/el-j/encoderCraft/issues/330)–[#336](https://github.com/el-j/encoderCraft/issues/336).

#### Objective & Context
Ingest newly unified and added codecs from upstream `storytold/craft-libs`: migrate fragmented video crates to canonical `craft-video` (introducing pure-Rust APV, MPEG-2/1, MPEG-4 Part 2, and FFV1), integrate professional broadcast audio codecs from `craft-audio` (Dolby Digital AC-3, E-AC-3, Apple Lossless ALAC, QOA), consolidate native AVI and MXF muxing via `craft-media`, deliver comprehensive subtitles and closed captions via `craft-captions`, integrate ICC color management and HDR gain maps via `craft-cms` and `craft-gainmap`, and support editorial timeline and project interchange (AAF, OMF, EDL, OTIO) via `craft-timeline` and `craft-aaf`.

#### Deliverables & Sub-Tasks:
1. [x] **M52.1: Unified craft-video Migration & New Video Codecs (APV, MPEG-2, MPEG-4 Part 2, FFV1) ([#330](https://github.com/el-j/encoderCraft/issues/330))** — Replace fragmented video codec crates with canonical `craft-video`, and wire up APV (RFC 9924), MPEG-2 (H.262) & MPEG-1, MPEG-4 Part 2, and FFV1 (RFC 9043) decoders and encoders with presets and inspector options.
2. [x] **M52.2: Broadcast Audio Codec Expansion (Dolby Digital AC-3 / E-AC-3, Apple Lossless ALAC, QOA) ([#331](https://github.com/el-j/encoderCraft/issues/331))** — Integrate `craft-audio` features `ac3-encode`, `eac3-encode`, `alac-encode`, and `qoa`, exposing multi-channel AC-3 (5.1 surround), E-AC-3, and ALAC in inspector audio settings.
3. [x] **M52.3: Native AVI & MXF Muxer Consolidation via craft-media ([#332](https://github.com/el-j/encoderCraft/issues/332))** — Replace local AVI and MXF bridges with canonical `craft-media` pure-Rust AVI demuxer/muxer (`craft_media::avi`), MXF partition writer (`craft_media::mxf`), and MPEG Systems demuxer (`craft_media::mpegts`).
4. [x] **M52.4: Comprehensive Captions & Subtitles Engine via craft-captions ([#333](https://github.com/el-j/encoderCraft/issues/333))** — Implement sidecar caption file exports (SRT, VTT, SCC, MCC, STL, TTML), embedded CEA-608 / CEA-708 closed captions, and burn-in subtitle overlays synchronized with the Inspector Captions tab.
5. [x] **M52.5: Color Management & HDR Gain Map Pipeline via craft-cms & craft-gainmap ([#334](https://github.com/el-j/encoderCraft/issues/334))** — Add ICC v2/v4 color profile parsing and evaluation (with black-point compensation) via `craft-cms` and ISO 21496-1 HDR gain map tone mapping via `craft-gainmap`.
6. [x] **M52.6: Editorial Timeline & Project Interchange via craft-timeline & craft-aaf ([#335](https://github.com/el-j/encoderCraft/issues/335))** — Integrate CMX 3600 EDL, Final Cut Pro 7 XML, and OpenTimelineIO (OTIO) JSON via `craft-timeline`, and AAF (Edit Protocol) & OMF 2.0 with embedded PCM audio essence via `craft-aaf`.
7. [x] **M52.7: End-to-End Blackbox Codec Matrix & Conformance Test Suite for Upstream Codecs ([#336](https://github.com/el-j/encoderCraft/issues/336))** — Synthetic test suite validating roundtrip transcode integrity, format bitstreams, metadata preservation, and GUI parameter sync across all newly added upstream codecs.

**Verification Gate:** `cargo xtask ci` passes 100% across formatting, clippy `-D warnings`, all unit/integration/fuzz tests, and architectural layer validation.

---

### Milestone 53: ArtCraft Ecosystem Consolidation & Shared Infrastructure Alignment
Tracked under Milestone [M53 - ArtCraft Ecosystem Consolidation & Shared Infrastructure Alignment](https://github.com/el-j/encoderCraft/milestone/31) addressing issues [#360](https://github.com/el-j/encoderCraft/issues/360)–[#363](https://github.com/el-j/encoderCraft/issues/363).

#### Objective & Context
Keep `encoderCraft` aligned with the upstream ArtCraft (`storytold/craft-libs`) consolidation and sibling-app conventions across FilmCraft, SoundCraft, and PhotoCraft: eliminate deleted sibling-app dependencies so `Cargo.lock` converges cleanly, adopt shared ArtCraft infrastructure (`craft-mcp-server`, `craft-jsonrpc`, `craft-docpath`, `craft-update`), and match CI/profile rules.

#### Deliverables & Sub-Tasks:
1. [x] **M53.1: Deleted Sibling Audio/Image Crate Migration & Unified `craft-libs` Pin ([#360](https://github.com/el-j/encoderCraft/issues/360))** — Migrated `filmcraft-aac`, `filmcraft-opus`, `effectcraft-opusenc`, `soundcraft-audio-io`, `soundcraft-dsp`, and `photocraft-codecs` onto `craft-audio`, `craft-audio-dsp`, and `craft-image-codecs`, pinned all workspace `craft-libs` entries to `fab45709`, and added `symphonia-bundle-flac` (`overflow-checks = false`) and `craft-video` (`opt-level = 3`) dev-profile overrides.
2. [x] **M53.2: Migrate `designcraft` & `texturecraft` Bridges to `craft-libs` ([#361](https://github.com/el-j/encoderCraft/issues/361))** — Replaced `designcraft-textimport` with `craft-docx` + `craft-wordmodel` (`crates/pipeline/src/document.rs`) and `texturecraft-formats`/`texturecraft-geom` with `craft-mesh` (`stl`, `obj`, `ply`, `gltf`, `fbx`, `dae`, `abc`), `craft-usd`, and `craft-zip` (`crates/pipeline/src/pipeline.rs`), eliminating `designcraft`, `texturecraft`, and duplicate `craft-libs#92d392cf` from `Cargo.lock`.
3. [x] **M53.3: Adopt Shared ArtCraft App Infrastructure ([#362](https://github.com/el-j/encoderCraft/issues/362))** — Integrated `craft-mcp-server` in `crates/mcp`, bounded `craft-jsonrpc` request reading in `crates/ipc`, `craft-docpath` stored-path classification in `crates/core`, and `craft-update` (`Updater` + `CheckResultDialog`) in `crates/ui-egui`.
4. [x] **M53.4: GitHub Workflows & Workspace Hygiene Parity ([#363](https://github.com/el-j/encoderCraft/issues/363))** — Added `.github/workflows/house-rules.yml` with the `craft-agents` rules block in `AGENTS.md`, enabled `monochrome_emoji_fonts` and complete `storytold/egui.git` workspace patches, and synchronized `craft-fonts-ref` across `.github/workflows/{ci,release}.yml`.

---

## 3. Risk Mitigation & Technical Contingencies

| Technical Risk | Likelihood | Impact | Architectural Mitigation |
|---|---|---|---|
| **Memory Exhaustion on 8K Video** | Medium | High | Bounded 8-frame ring buffers with backpressure; pooled frame buffer recycling. |
| **Corrupt / Hostile Media Files** | High | Critical | `#![deny(clippy::unwrap_used)]` workspace-wide; `proptest` bitstream fuzzing; `catch_unwind` panic boundaries. |
| **Premature Watch Folder Triggers** | High | Medium | 3-stage settle-delay protocol probing file byte stability and exclusive file locks. |
| **Unsupported Exotic Video Formats** | Low | Low | Transparent subprocess bridge to system `ffmpeg` (Option A from `plan-draft-00.md`) when native codec is unavailable. |
| **UI Stutter During Heavy Encodes** | Low | Medium | Strict decoupling of UI thread from transcode workers; lockless atomic progress polling (`AtomicU64`). |
