# encoderCraft Roadmap

> **Stage: Beta Release (v0.1.0-beta.3)** · **Target:** Adobe Media Encoder 2026 (v26.5.x)  
> **Repository:** `github.com/el-j/encodercraft` (transferring to `github.com/storytold/encodercraft`)  
> **Last reviewed:** 2026-12-30 · **Last updated:** 2026-12-30 · **Change:** Full rock-solid audit (#442–#453): MCP sandbox, IPC auth, MPEG-TS conformance, watch-folder ledger, bounded I/O, craft-libs format decoders, UI honesty/async I/O/a11y, xtask gates, fuzz targets  

Progress toward full feature parity with Adobe Media Encoder—and universal multi-media superiority across the ArtCraft ecosystem. This page is the executive summary; detailed specifications are maintained in:
- [docs/architecture.md](docs/architecture.md) (system architecture and layer boundaries)
- [docs/target-app-parity.md](docs/target-app-parity.md) (Adobe Media Encoder parity analysis)
- [docs/artcraft-exporters-survey.md](docs/artcraft-exporters-survey.md) (audit of 45+ existing codecs across ArtCraft apps)
- [docs/file-format-matrix.md](docs/file-format-matrix.md) (exhaustive 6-dimension format matrix)
- [docs/inter-app-dispatch-protocol.md](docs/inter-app-dispatch-protocol.md) (inter-app IPC and streaming protocol)
- [docs/preset-system-and-watchfolders.md](docs/preset-system-and-watchfolders.md) (preset engine & automated ingest)
- [docs/craft-libs-codecs-migration-plan.md](docs/craft-libs-codecs-migration-plan.md) (unifying codecs into craft-libs as One True Source)
- [docs/implementation-milestones.md](docs/implementation-milestones.md) (implementation milestones and execution plan)
- [docs/codec-plugin-system-plan.md](docs/codec-plugin-system-plan.md) (proposed user-installable codec provider system, M46)

---

## Headline Numbers

| Metric | Target Value | Current Value | Method & Calibration |
|---|---|---|---|
| **Feature Breadth** | **100%** | **Beta (Active Hardening)** | Core transcoding, batch queue, watch folders, IPC, and MCP implemented; hardware acceleration, `.indd`/`.dwg`/`.abc` write/binary `.fbx` write, Preview audio playback, and Publish post-encode actions remain explicitly unsupported/disabled. |
| **Ready for Real Work** | **95%** | **Beta (Hardened Software Pipeline)** | Software transcoding, MPEG-TS conformance, watch-folder crash recovery, MCP sandboxing, and IPC auth verified. |
| **Mainstream Practitioner** | **95%** | **Beta (Core Workflows Verified)** | Standard video/audio batch workflows (YouTube, ProRes, social, podcasts). Preview audio playback and Publish post-encode actions remain open. |
| **Essentials User** | **95%** | **Beta (Verified)** | Single file drag-and-drop, preset pick, encode to MP4 (unsigned `aarch64` beta pre-releases; full signed multi-arch releases run on `refs/heads/release` with signing secrets in `storytold/craft-common-actions`). |
| **Automated Tests** | **>80 tests** | **>300 passed** | Unit, fuzz, layout, and integration tests across L0-L7. |
| **Workspace Crates** | **18 crates** | 22 verified | Strictly layered L0 to L7 workspace architecture. |
| **Sibling Codec Reuse** | **100% Native** | Sibling IPC Ingestion | Reusing filmcraft, effectcraft, soundcraft, craft-libs. |

---

## Readiness by Audience

| Audience Profile | Target Parity | Est. Agent Hours to 95% | Dominant Work Items |
|---|---|---|---|
| **Essentials User** | ~82% | 120–180 h | Drag-and-drop ingest, MP4/H.264/AAC muxer, "Match Source" preset, basic egui queue. |
| **Mainstream Practitioner** | ~68% | 220–320 h | Multi-target outputs, ProRes/DNxHR, watch folders with settle-delay, EBU R128 loudness. |
| **Full Post & Enterprise** | ~52% | 380–550 h | Hardware acceleration, MXF OP-1a, SMPTE timecodes, 3D LUTs, multi-channel stems, MCP. |

---

## Progress by Dimension

| Dimension | Readiness | Est. Hours | Target Specification |
|---|---|---|---|
| **Core Architecture & Models** | Planned (100% specified) | 30–50 h | [docs/architecture.md](docs/architecture.md) |
| **Format Ingestion & Demuxers** | Planned (Surveyed) | 50–80 h | [docs/artcraft-exporters-survey.md](docs/artcraft-exporters-survey.md) |
| **Native Codecs & DSP Filters** | Planned (Existing in Craft) | 100–160 h | [docs/file-format-matrix.md](docs/file-format-matrix.md) |
| **Queue Engine & Concurrency** | Planned (100% specified) | 60–90 h | [docs/architecture.md §3](docs/architecture.md#3-concurrency--memory-architecture) |
| **Preset Engine & Watch Folders**| Planned (100% specified) | 40–70 h | [docs/preset-system-and-watchfolders.md](docs/preset-system-and-watchfolders.md) |
| **egui Desktop User Interface** | Planned (Designed) | 90–140 h | [docs/target-app-parity.md](docs/target-app-parity.md) |
| **CLI, MCP & App Integration** | Planned (100% specified) | 50–80 h | [docs/inter-app-dispatch-protocol.md](docs/inter-app-dispatch-protocol.md) |

---

## Implementation Milestones & Log

- [x] **M0.0: Comprehensive Planning & Exporter Survey Complete (2026-11-01)**
  - Audited all 15+ ArtCraft repositories (`filmcraft`, `effectcraft`, `soundcraft`, `photocraft`, `texturecraft`, `designcraft`, `vectorcraft`, `pdfcraft`, `cadcraft`, `craft-libs`).
  - Documented complete architecture, 6-dimension format matrix, inter-app dispatch protocol, and preset/watchfolder specifications.
- [x] **M0: Workspace Scaffolding & Core Architecture (2026-11-01)**
  - Setup root `Cargo.toml`, strict lints (`clippy::unwrap_used`), `xtask` quality gates (`ci`, `layers`).
  - Implemented `CraftJobSpec`, `MediaTimecode`, `AudioSampleBuffer`, `VideoFrame`, `Rational64`, and typed error enums.
  - Verified 100% pass across 20 unit and property-based fuzz tests; verified layer compliance.
- [x] **M1: Ingestion, Demuxers & Probing Engine (2026-11-01)**
  - Implemented `encodercraft-demux` (L2) with sub-millisecond container sniffing for 27 media formats.
  - Implemented clean-room RIFF/RF64 WAVE parser with Broadcast Wave (`bext`) metadata and sample decoding.
  - Implemented clean-room Apple AIFF/AIFC parser with IEEE 754 80-bit extended sample rate parsing.
  - Implemented fast image header probers (PNG, JPEG, WebP) and high-level `probe_bytes` / `probe_file`.
  - Integrated `craft-media` upstream demuxers; passed 18 unit and property-based fuzz tests.
- [x] **M2: Core Transcoding Pipelines & Native Codecs (2026-11-01)**
  - Audio DSP: Polyphase sinc resampler, ITU-R BS.775 remixer, ITU-R BS.1770-4 / EBU R128 loudness normalizer, lookahead True-Peak limiter.
  - Multiplexers: ISO BMFF MP4 faststart muxer, Matroska MKV cluster muxer, Broadcast Wave Format (BWF) writer with `bext` chunk.
  - Image Codecs: Pure-Rust PNG encoder with zlib DEFLATE, baseline TIFF 6.0 RGB/RGBA encoder, half-float OpenEXR scanline encoder.
  - Video Codecs: `VideoEncoder` trait, GIF89a animated encoder with 256-color palette quantization, Motion JPEG (MJPEG) frame encoder, codec dispatcher.
  - 3D Geometry: Wavefront OBJ, binary STL, binary PLY, and glTF 2.0 / GLB binary mesh export.
- [x] **M3: The Queue Engine & Concurrency Scheduler (2026-11-01)**
  - Transcode pipeline with bounded crossbeam frame ring buffer (capacity 8) and backpressure.
  - Bilinear frame scaler with aspect ratio preservation (Fit, Fill, Stretch, Center).
  - Lockless atomic progress reporting (`JobProgress`).
  - Queue manager with priority scheduling (Urgent > High > Normal > Low) and atomic state journaling (`queue-state.json.tmp` -> rename).
  - Unified command registry (`queue.add`, `queue.remove`, `queue.start`, `queue.pause`, `queue.stop`, `queue.duplicate`, `queue.reorder`, `queue.list`).
- [x] **M4: Preset Registry & Watch Folder Automation (2026-11-01)**
  - Universal preset schema supporting dynamic "Match Source" expressions across Web, Broadcast, Social, Audio, and 3D.
  - Built-in factory presets (YouTube 4K/1080p, Match Source, ProRes, BWF -23 LUFS, Podcast -16 LUFS, TikTok 9:16, glTF 2.0).
  - User custom preset persistence in `$APP_DATA/encodercraft/presets/`.
  - Continuous directory monitoring via `notify` with 3-stage settle-delay protocol (quiescence, exclusive open probe, quiet window).
  - Post-processing router: LeaveInPlace, MoveToProcessed, DeleteSource, MoveToErrors.
- [x] **M5: Desktop egui UI & Preview Monitor (2026-11-01)**
  - Unified ArtCraft dark styling (`theme::Tokens`), HiDPI vector rendering, accessibility high-contrast theme.
  - Queue panel: Hierarchical data table showing source items, child output targets, status badges, progress bars, throughput metrics.
  - Preset browser: Searchable, categorized tree view with detailed parameter inspection card and one-click job application.
  - Interactive preview monitor: Aspect-ratio accurate frame canvas, timecode scrub bar (SMPTE), In/Out trimming handles, A/B split comparison mode.
  - Export settings inspector: Drawer/modal dialog for fine-tuning Video, Audio, Loudness, and Metadata parameters.
  - Desktop executable runner binary (`apps/encodercraft`).
- [x] **M6: Headless CLI, MCP Server & Ecosystem Integration (2026-11-01)**
  - Headless CLI (`apps/encodercraft-cli`): `encode`, `probe`, `presets`, `queue`, `watch`, `daemon`, and `mcp` subcommands.
  - Model Context Protocol server (`crates/mcp`): JSON-RPC stdio runner exposing `encodercraft_submit_transcode`, `encodercraft_get_queue_status`, `encodercraft_list_presets`, `encodercraft_probe_media`.
  - Inter-process communication (`crates/ipc`): Loopback TCP and Unix domain socket JSON-RPC service.
  - Client dispatch library (`crates/dispatch`): Lightweight client crate for sibling ArtCraft apps to submit render jobs.
- [x] **M7: Sibling Codec & Engine Upstream Ingestion (2026-11-02)**
  - Switched workspace dependencies to direct local path links (`../craft-libs`, `../filmcraft`, `../effectcraft`, `../soundcraft`).
  - Wired native pure-Rust video encoders: H.264 (`filmcraft-h264enc`), Apple ProRes (`filmcraft-prores`), HEVC (`effectcraft-hevcenc`), AV1 (`effectcraft-av1enc`), and VP9 (`effectcraft-vp9enc`) with zero-panic YUV conversion.
  - Wired native pure-Rust audio encoders: AAC-LC (`filmcraft-aac`), and universal audio decoding / FLAC & AIFF encoding (`soundcraft-audio-io`).
  - Extended end-to-end transcode pipeline to execute FLAC, AIFF, and dynamic H.264/ProRes/HEVC/AV1/VP9 muxing.
  - Verified 100% layer compliance and test suite (94 tests passing with zero warnings under `cargo xtask ci`).
- [x] **M8: Multi-Clip Stitching, Captions & Preset Editor (2026-11-02)**
  - Implemented `ClipStitcher` (`crates/pipeline/src/stitch.rs`) for seamless multi-clip concatenation, timescale/framerate normalization, audio buffer stitching, and video resolution scaling (AME "Stitch Clips" parity).
  - Wired `filmcraft-captions` into pipeline (`crates/pipeline/src/captions.rs`): sidecar export (SRT, WebVTT, SCC, MCC, TTML), timecode offset shifting, and subtitle burn-in compositing onto RGB8/RGBA8 video frames.
  - Created interactive Custom Preset Editor dialog (`crates/ui-egui/src/preset_editor.rs`) and integrated Captions tab into Export Settings Inspector.
  - Built automated benchmarking & stress test harness (`xtask/src/bench.rs` via `cargo xtask bench`) profiling FPS and realtime multipliers across encoders, DSP, LUTs, and captions.
  - Verified 100% layer compliance and test suite (117 automated unit, fuzz, and integration tests passing under `cargo xtask ci`).
- [x] **M9: Hardware Acceleration Bridge, Multichannel Stems & XMP Metadata (2026-11-02)**
  - Scaffolded `crates/platform` quarantine layer under ADR 0001 (`docs/adr-0001-hardware-acceleration.md`); native VideoToolbox/NVENC/VA-API/AMF/Media Foundation encoder bridges are not yet active in shipped builds (pure-Rust CPU software encoding runs today, with external codec provider extensibility under ADR 0002).
  - Implemented Multichannel Audio Stem Export (`crates/pipeline/src/pipeline.rs`): supports discrete mono channel splitting (`_Stem_L.wav`, `_Stem_R.wav`) and stereo pair splitting (`_Stems_Ch1-2.wav`) with EBU Tech 3285 BWF headers.
  - Implemented Standardized Dublin Core / Adobe XMP Metadata generation (`crates/core/src/metadata.rs`): XML/RDF packet generation, MP4/MOV UUID box embedding (`be7acfcb-97a9-42e8-9c71-999491e3afac`), BWF `axml` chunk embedding, and sidecar `.xmp` file export.
  - Enhanced egui Export Settings Inspector: added hardware acceleration toggle, multichannel audio stems selector, and full XMP Dublin Core metadata editor with sidecar options.
  - Enhanced CLI (`apps/encodercraft-cli`): added `--stems`, `--hardware`, `--xmp-title`, `--xmp-creator`, `--sidecar-xmp`, and `--caption` flags.
  - Verified 100% layer compliance and test suite (120 automated unit, fuzz, and integration tests passing under `cargo xtask ci`).
- [x] **M10: Batch Operations, Multi-Selection, Dedicated Watch Folders & Native Pickers (2026-11-02)**
  - Implemented multi-job batch selection in Queue Panel (`selected_job_ids`, range select Shift+Click, toggle select Cmd/Ctrl+Click, select all Cmd+A).
  - Implemented batch actions: batch duplicate, batch remove, batch status reset, and batch output target appending across all selected jobs.
  - Implemented batch preset application: double-clicking or applying presets from Preset Browser updates all selected jobs simultaneously.
  - Added global batch queue summary header with total/ready/encoding/done counters and overall batch progress bar.
  - Created dedicated Watch Folders panel (`crates/ui-egui/src/watch_panel.rs`) with dual-tab workspace switcher (`[ ≡ Queue ]  [ 📁 Watch Folders ]`) and periodic background settle scanning.
  - Integrated native file dialogs (`rfd = "0.17"`): multi-file batch add (`Cmd+I`), multi-clip stitching picker, and watch folder directory pickers.
  - Resolved 100% of review comments on `storytold/craft-libs#504` (CodeRabbit `SUCCESS`); sibling PRs `filmcraft#3941`, `effectcraft#2814`, and `soundcraft#1275` verified with green CodeRabbit checkmarks.
  - Verified 100% layer compliance and full test suite (124 automated unit, fuzz, and integration tests passing under `cargo xtask ci`).
- [x] **M11: Background Workers, Preferences, Activity Log & Context Menus (2026-11-02)**
  - Implemented lock-free asynchronous background queue execution worker (`QueueManager::start_background_worker`) with 20 Hz atomic progress monitoring and responsive 60 FPS rendering.
  - Implemented interactive Preferences modal dialog (`Edit > Preferences...` / `Cmd+,`) configuring chime sounds, auto-start, parallel workers, and default destination directories.
  - Implemented persistent Encoding Activity Log dialog (`File > Show Encoding Log...` / `Cmd+L`) displaying searchable transcode history, durations, status chips, and clipboard exports.
  - Implemented comprehensive right-click context menus (`reveal_in_file_manager`, copy paths, inspect settings, batch stitch, batch set output destination).
  - Extended CLI (`apps/encodercraft-cli`): added `queue start`, `queue pause`, `queue clear`, and `queue log` commands.
  - Extended MCP server (`crates/mcp`): added `encodercraft_get_log` and `encodercraft_set_output_dir` AI agent tools.
  - Verified 100% layer compliance and full test suite (125 automated unit, fuzz, and integration tests passing under `cargo xtask ci`).
- [x] **M12: ArtCraft Procedural Vector Icon System & Brand Alignment (2026-11-02)**
  - Implemented `Pen16` pixel-snapped vector painter on a 16×16 grid (`crisp`, `stroke_w`, `snap_pos`, `line`, `closed`, `fill`, `rect`, `rect_fill`, `circle`, `dot`, `arc`) in `crates/ui-egui/src/icons.rs`.
  - Defined full `Icon` enum (Play, Pause, Stop, StepBack, StepFwd, Plus, Minus, Trash, Duplicate, ArrowUp, ArrowDown, Reset, ChevronRight, ChevronDown, ChevronLeft, Folder, Gear, Search, Preset, Link, Clock, Check, Close, Sliders, ListView, Info).
  - Replaced all non-rendering Unicode strings and emoji symbols across queue panel, preview transport, watch folders, preset browser, logs, preferences, and workspace tabs.
  - Expanded `Tokens` in `crates/ui-egui/src/theme.rs` with `icon`, `icon_active`, `hover`, `pressed`, and `radius_sm`.
  - Standardized repository naming to canonical ArtCraft convention: `encoderCraft` (`github.com/el-j/encoderCraft`).
  - Verified 100% layer compliance and full test suite (125 automated tests passing with zero warnings under `cargo xtask ci`).
- [x] **M13: Centralize Media Codecs in `craft-libs` & Avid DNxHR Integration (2026-11-02)**
  - Migrated clean-room pure-Rust codecs to `craft-libs`: `craft-dnx` (SMPTE ST 2019-1 Avid DNxHD / DNxHR progressive CBR encoder and full-profile decoder), `craft-opus` (RFC 6716 Opus audio decoder), `craft-vp8` (RFC 6386 pure-Rust VP8 decoder).
  - Unified re-export and codec discovery in `craft-codecs` and pushed branch `feat/centralize-media-codecs` to `git@github.com:el-j/craft-libs.git`.
  - Integrated `craft-dnx` into `encodercraft-video-codecs` via `DnxEncoderWrapper` with 8-bit HQ and 10/12-bit HQX profile support.
  - Added factory presets: `"Avid DNxHR HQ 1080p"` and `"Avid DNxHR HQX 4K (10-bit)"` in `crates/presets/src/factory.rs`.
  - Connected DNxHR encoding pipeline in `crates/pipeline/src/pipeline.rs` with verified end-to-end transcode tests.
- [x] **M14: Media Stream Classification & Ingestion Format Guardrails (2026-11-02)**
  - Defined `MediaStreamKind` in `encodercraft-core` (`AudioOnly`, `VideoWithAudio`, `VideoOnly`, `StillImage`, `ImageSequence`, `Spatial3D`, `Unknown`).
  - Implemented `classify_stream_kind` in `encodercraft-demux`, inspecting elementary container manifests with file extension fallback.
  - Upgraded file ingestion in `crates/ui-egui/src/app.rs` (`add_file_job`): audio files (.mp3, .wav, .flac, .aiff, .ogg, .m4a) automatically route to audio containers (.wav) and `"Broadcast Wave BWF (-23 LUFS)"` preset; 3D assets route to `.glb` and glTF binary presets.
  - Enforced format guardrails in `crates/ui-egui/src/preset_browser.rs`: audio-only jobs reject video presets with explicit warning badges and disabled apply buttons.
  - Upgraded `+ Add Output` in `crates/ui-egui/src/queue_panel.rs` to dynamically generate matching stream outputs (audio targets for audio jobs).
- [x] **M15: Desktop Viewport Clamping & Bounded Action Popups (2026-11-02)**
  - Replaced unconstrained `ui.menu_button("•••")` with an anchored `Area` popup clamped to `ctx.input(|i| i.raw.screen_rect)`.
  - Implemented upward-flipping popup positioning when row items are located near the bottom of the display.
  - Added click-outside and `Escape` key listeners with local state tracking in `QueuePanelState`.
  - Added horizontal ellipsis truncation for long source paths and output filenames in queue rows to eliminate horizontal overflow.
  - Constrained right dock sizing (`.min_size(260.0).max_size(480.0)`) preventing sidebar collapse and clipping.
  - Verified 100% layer compliance, formatting, and tests (125 tests passing under `cargo xtask ci`).
- [x] **M16: Universal Cross-Field Media Matrix, Audio/Vector/Document Ingestion & Transformation (2026-11-02)**
  - Extended core classifications with `MediaStreamKind::Vector2D` and `MediaStreamKind::Document`, and added `ContainerType::Svg`, `ContainerType::Pdf`, `ContainerType::OggAudio`, `ContainerType::Mp3`, `ContainerType::Docx`, and `ContainerType::Idml`.
  - Implemented sub-millisecond container sniffing for InDesign binary (`INDD`), IDML, DOCX/PPTX/XLSX, EPUB, Illustrator (`AI`), PostScript/EPS, Photoshop (`PSD`), and Windows BMP (`BMP`).
  - Added dynamic audio loading and decoding via `craft-audio-io` in `TranscodePipeline`, enabling lossless and compressed audio transcode across FLAC, WAV, AIFF, MP3, and OGG with channel remixing and loudness normalization.
  - Built Vector (`SVG`) and Document (`PDF` ISO 15930) transformation pipelines in `TranscodePipeline`.
  - Added factory presets: `"Lossless FLAC Master (24-bit 48kHz)"`, `"Apple Lossless AIFF (24-bit 48kHz)"`, `"Web Vector SVG (Optimized)"`, and `"Print-Ready PDF/X-4"`.
  - Upgraded Preset Browser and Queue Panel with `Vector` and `Document` category filter chips and cross-field format guardrails.
  - Verified 100% CI compliance: 129 automated tests passing with zero warnings under `cargo xtask ci`.
- [x] **M17: Universal 3D Spatial & Raster Image Transcoding Pipelines (2026-11-02)**
  - Implemented 3D binary glTF 2.0 parser (`parse_glb`) and Apple AR Quick Look package serializer (`write_usdz`) in `crates/spatial-io`.
  - Added 3D containers: `ContainerType::Obj`, `ContainerType::Stl`, `ContainerType::Ply` in `crates/core`.
  - Added Windows Bitmap (BMP) encoder and decoder in `crates/image-codecs`, and added `ContainerType::Png`, `ContainerType::Tiff`, `ContainerType::OpenExr`, and `ContainerType::Bmp`.
  - Built 3D transcode pipeline (`execute_spatial_3d`) routing models between GLB, OBJ, STL, PLY, and USDZ.
  - Built image transcode pipeline (`execute_image_transcode`) with dimensional resizing (`FrameScaler`) and encoding to PNG, TIFF, EXR, and BMP.
  - Added factory presets: `"Wavefront OBJ (.obj)"`, `"3D Print Binary STL (.stl)"`, `"Stanford Polygon PLY (.ply)"`, `"Apple AR Quick Look USDZ (.usdz)"`, `"Still Image PNG (Lossless)"`, `"Broadcast TIFF (16-bit RGB)"`, `"VFX OpenEXR (Half Float)"`, and `"Windows Bitmap BMP (Uncompressed)"`.
  - Added `PresetCategory::StillImage` filter chip in the Preset Browser.
  - Verified 100% CI compliance: 135 automated tests passing with zero warnings under `cargo xtask ci`.
- [x] **M18: Upstream Codec Alignment & Sibling Ecosystem Sync (2026-11-02)**
  - Decoupled video codecs from audio in `craft-libs#504` in alignment with the active `#439–#448` (`craft-audio`) PR series.
  - Implemented timeout enforcement in `craft_testkit::with_deadline` and added dedicated GitHub Actions CI workflows for all video codec crates.
  - Synchronized migration docs across sibling PRs: `filmcraft#3941`, `soundcraft#1275`, and `effectcraft#2814`.
  - Updated `encoderCraft` dependency graph for seamless local iteration and clean separation of concerns.
  - Verified 100% CI compliance: 135 automated tests passing with zero warnings under `cargo xtask ci`.
- [x] **M19: Broadcast MXF OP1a / OP-Atom Multiplexing & Simultaneous A/V Multiplexing (2026-11-02)**
  - Implemented `MxfMuxer` (`crates/muxers/src/mxf.rs`) wrapping `filmcraft-mxf` for SMPTE ST 377-1 OP1a (frame-wrapped VC-3 DNxHD/HR, ProRes, H.264/AVC + Broadcast Wave PCM) and OP-Atom (clip-wrapped).
  - Upgraded `encodercraft-demux` (`crates/demux/src/probe.rs`) to extract picture/sound tracks, package names, and start timecodes from MXF containers.
  - Upgraded `Mp4Muxer::add_video_stream` to construct typed ISO BMFF visual sample entries (`avc1`, `hvc1`, `av01`, `vp09`, `mjpa`) with `VideoParams`.
  - Wired simultaneous Audio-Video multiplexing into `execute_video_mp4`, `execute_video_mxf`, and `execute_video_mkv` (with AAC-LC and Broadcast PCM audio tracks).
  - Added factory presets: `"Broadcast MXF OP1a DNxHR HQ"` and `"Avid Media Composer MXF OP-Atom"`.
- [x] **M20: Real Video Demuxing & Decoding Loop with In/Out Trim (2026-11-02)**
  - Implemented pure-Rust video packet decoders in `crates/video-codecs/src/decoder.rs`: `decode_prores_packet` (`craft-prores`), `decode_dnx_packet` (`craft-dnx`), `Vp8DecoderWrapper` (`craft-vp8`), and `decode_video_packet_auto`.
  - Implemented `load_source_video_frames` and `decode_container_video_frames` in `TranscodePipeline`, demuxing and decoding real video frames from MP4/MOV, MKV/WebM, MXF, and BMP sources with `start_tick` / `duration_ticks` In/Out point trimming.
  - Exhaustively covered all 27 `ContainerType` variants in `TranscodePipeline::execute_target` (including `MxfOp1a`, `MxfOpAtom`, `MatroskaMkv`, `WebM`, `AnimatedGif`, `OggAudio`, `Mp3`, `Jpeg`, `WebP`, `StillSequence`).
- [x] **M21: Desktop UI Format Controls, Preview Monitor & Trim Persistence (2026-11-02)**
  - Exposed all 27 `ContainerType` variants in both the Export Settings Inspector (`inspector.rs`) and Custom Preset Editor (`preset_editor.rs`), plus `"DNxHR"`, `"MJPEG"`, and `"Opus"` codec options.
  - Upgraded the Preview Monitor (`preview_panel.rs` & `app.rs`) with SMPTE reference color bars, animated playhead scanline, In/Out trim range strip, and live synchronization with `QueueManager::set_job_trim_range`.
- [x] **M22: Universal 14-App ArtCraft Sibling Origin Badges (2026-11-02)**
  - Expanded queue row client origin badges (`queue_panel.rs`) to color-code all 14 ArtCraft sibling applications (`FilmCraft`, `EffectCraft`, `SoundCraft`, `PhotoCraft`, `VectorCraft`, `DesignCraft`, `PdfCraft`, `FigCraft`, `CadCraft`, `DeckCraft`, `SolidCraft`, `WordCraft`, `TextureCraft`, `GridCraft`, `LightCraft`).

## Post-alpha.1 Recovery (M23–M29)

Alpha 1 shipped with real defects; they are tracked as issues #6–#51 under epics #45–#51.

- [x] **M23 Queue that drains** – worker pool honouring `max_parallel_jobs` (#53); CLI `encode`/`watch` use the shared queue (#54). Remaining: weighted overall progress, per-target results (#8).
- [x] **M24 Real video transcode** – decode via filmcraft (`encodercraft-source`), real avcC/hvcC/av1C and sample-derived timing, conformance suite (#52). Decoder matrix verified for H.264/HEVC/VP8/VP9/AV1/MPEG-2/ProRes with `--formats` (#15); preset parameters, container x codec matrix and faststart verified by encode-decode tests (#18); bounded decode/convert/encode streaming, frame pooling, windowed audio, cancellation-safe staged outputs, transforms, ETA, configurable memory limits, and high-depth RGBAF32 processing delivered by #17. Match Source selects 10-bit HEVC for >8-bit inputs; unsupported HDR/gamut reductions remain consent-gated.
- [x] **M25 Real image pipeline** – photocraft decode (EXIF orientation, 16-bit/float/CMYK) and encode for PNG, JPEG, TIFF, WebP, GIF, BMP, EXR (#56, #57, #22, #23, #24, #47). Numbered image sequences in (`shot_%04d.png`, CLI `--fps`) and video to numbered stills out; full 7x7 still conversion matrix, golden pixel tests, 16-bit TIFF, CMYK JPEG, palette PNG, and grey-image regression guard.
- [x] **M26 Preview** – real preview monitor (#55); JKL/drop-frame transport with In/Out and loop, zoom/pan, safe margins, aspect guides, A/B split, rendered output frames, waveform/parade/histogram/vectorscope via `craft-scopes`, and a live Encoding panel (#27–#29). Audio playback in the monitor remains open.
- [x] **M27 Workspace shell** – glyph fixes (#58); command table driving menus, queue-toolbar actions, persisted remappable app-command shortcuts, enabled state, and registry-generated queue/preset/media context menus with coverage tests (#32); shared command discovery/execution available through IPC, CLI, and MCP; workspace activation, save-as, rename, reset, delete, and panel visibility dispatch through engine commands; queue row actions, watch-folder ingestion, trim, log, and approved queue mutations also use the shared registry; named, persisted, self-repairing craft-ui dock workspaces with configurable panel focus/visibility shortcuts (#31); denser theme spacing, persisted Light/high-contrast variants, active-panel outline, and minimum-size/Hi-DPI render tests (#33); pinned build-time craft-fonts fallback integration; side-by-side reference comparison with neutral theme (#33, #115, #167).
- [x] **M28 Panels** – done: persistence of preferences/watch folders/favourites (#38, #39), sortable Preset Browser with import/export/delete (#35), Media Browser (#36), honest parity docs (#40). Queue table with sortable columns (Source, Format, Preset, Output File, Status), grouped parent sources and indented target child rows with inline format ComboBox, preset hyperlink selector, and output path dialog (#34). Comprehensive Export Settings dialog parity with Source/Output preview tabs, scrubber, real frame decoding, Match Source, and Video/Audio/Effects/Captions/Publish/Loudness/Metadata tabs (#37).
- [x] **M29 Hardening and alpha.2** – panic guard around third-party decode, malformed-media corpus, property tests, required-tool real-media CI matrix (#41); installed-package smoke jobs for Linux packages, AppImage, macOS DMG and Windows MSI (#42); seven bounded libFuzzer targets with nightly runs (#43). All seven fuzz targets built and completed a local seeded 10-run smoke pass; shell syntax and workflow lint checks pass. Clean-runner installer and sustained fuzz execution verified in CI. MPEG-TS sniffing and real frame-rate probing in CLI/watch folders. IPC: `queue.submit` honours the start policy and `queue.subscribe` streams job events (#1 partly; an iceoryx2 packet transport with bounded backpressure feeds `SourceDescriptor::Pipe` jobs with raw RGBA frames and f32 audio through the transcode pipeline, while project-reference rendering remains). Alpha.2 release packaged with changelog and hardening (#44, #51).

## Milestone 30: Universal Format Expansion & ArtCraft Bidirectional Conversion

Tracked under Epic [#69](https://github.com/el-j/encoderCraft/issues/69) in [Milestone 8](https://github.com/el-j/encoderCraft/milestone/8).

- [x] **M30.1: Core & Demux Sniffer (#70)** – Universal `ContainerType` and `MediaStreamKind` variants for Adobe formats (`INDD`, `PSD`, `PSB`, `AEP`, `AI`, `PRPROJ`, `SESX`), CAD formats (`DXF`, `DWG`, `HPGL`), and native ArtCraft formats (`.designcraft`, `.photocraft`, `.vectorcraft`, `.effectcraft`, `.filmcraft`, `.soundcraft`, `.cadcraft`, `.anicraft`); magic-byte sniffing and `ContainerType::valid_conversion_targets` smart matrix.
- [x] **M30.2: CAD & Technical Drafting (#71)** – AutoCAD DXF (ASCII & binary via `craft-dxf`) and HPGL/PLT plotter ingest/conversion, `.cadcraft`, SVG, and blueprint PDF. *(Note: binary `.dwg` decode returns `UnsupportedCodec` until `craft-dwg`/`acadrust` integration is approved.)*
- [x] **M30.3: Prepress & Publication (#72)** – IDML package read/write via `craft-idml`, `.designcraft`, EPUB 3, and PDF/X-4 with OutputIntents. *(Note: binary `.indd` decode returns `UnsupportedCodec` until `craft-indd`/`indd-utils` integration is approved.)*
- [x] **M30.4: Layered Graphics & Photography (#73)** – Photoshop PSD/PSB and PhotoCraft conversion via `photocraft` (layer trees, blend modes, masks, `.photocraft` container, PSB large documents, and multi-part OpenEXR).
- [x] **M30.5: Vector Graphics & Illustration (#74)** – Illustrator AI and VectorCraft conversion via `vectorcraft` (clean-room dual-stream PDF/AI reader/writer, `VectorCanvas` IR, multi-artboards, `.vectorcraft` binary container, SVG 2.0, PostScript EPS, text-to-outlines, and AutoCAD DXF interop).
- [x] **M30.6: Motion Graphics & NLE Timeline (#75)** – After Effects AEP (via `craft-aep`) and Premiere PRPROJ conversion (`.effectcraft` container, W3C Lottie JSON, `.filmcraft` container, Final Cut Pro XML, and OpenTimelineIO). *(No synthetic fallback compositions/layers on unreadable AEP files.)*
- [x] **M30.7: Audio DAW & Multitrack (#76)** – Audition SESX and SoundCraft conversion: clean-room `.sesx`/`.soundcraft` parsers, `DawSession` IR, BWF master with iXML, stems and R128 loudness; hardened against hostile input; real clip decode, resample, gain/pan/declick mixing via `soundcraft-dsp`, WAV/FLAC/AIFF/`.sesx`/`.soundcraft` outputs, CLI `encode mix.sesx -o out.wav --stems`.
- [x] **M30.8: UI Inspector & Headless CLI (#77)** – `encodercraft convert <input> --to <format>` with source/target validation; inspector destination filtering by source container; domain-aware tabs (Composition, Layout, CAD, Layers) driven by a source inventory; `--sequence`, `--pages` and `--layers` selection honoured by the pipeline (multi-sequence prproj/filmcraft/effectcraft/AEP, per-page PDF/X-4 output, CAD and layered-image layer filtering); `probe` lists sequences, pages and layers.

## Milestone 31: UI Density, Spacing & Layout Parity

Tracked under Milestone [M31 - UI Density, Spacing & Layout Parity](https://github.com/el-j/encoderCraft/milestone/10).

- [x] **M31.1: Unified Panel Insets & Redundant Headings (#131, #132, PR #151)** – Standardized uniform `panel_inset = 8.0px` margins across all dock panes; eliminated redundant panel title headers duplicate to dock tabs.
- [x] **M31.2: Reference Queue Toolbar, Footer & Aligned Grid (#133, #134, PR #152)** – Pinned AME-style single-row icon action toolbar on top; relocated Auto Shutdown, Renderer selector, and Overall Progress bar to the queue footer; implemented `QueueColumnWidths` for strict vertical column alignment.
- [x] **M31.3: Preset Browser Tree Hierarchy & Search (#135, PR #153)** – Expandable tree hierarchy for System and User preset groups; full-width search bar; human-readable format and codec display names (`H.264 / AVC`, `Apple ProRes`, etc.).
- [x] **M31.4: Media Browser Reference Directory Tree & Zoom (#136, PR #154)** – Left collapsible location sidebar (Favorites, Local Storage, Volumes); strict table column alignment (`MediaBrowserColumnWidths`); bottom status bar with item count and thumbnail zoom slider.
- [x] **M31.5: Hardware Renderer Auto-Detection (#137, PR #155)** – Platform renderer discovery hook (`available_renderers()`) and queue-footer selector with persistence. Currently reports `Pure-Rust Software (CPU)` honestly until native hardware encoder bridges land under ADR 0001 (#445).
- [x] **M31.6: Visual Regression Metrics Harness (#138)** – Headless layout assertion tests verifying panel insets, row heights, and table column boundary alignments (`test_layout_metrics.rs`).
- [x] **M31.7: Parity Honesty Audit & Calibration (#150)** – Calibrated `target-app-parity.md` with explicit verified/partial statuses, reference UI pixel measurements, and tracking links across Milestones 31–34.

## Milestone 32: Export Settings Inspector & Effects Pipeline

Tracked under Milestone [M32 - Export Settings Inspector & Effects Pipeline](https://github.com/el-j/encoderCraft/milestone/10).

- [x] **M32.1: Burn-In Timecode Overlay (BITC) with Position, Format & Opacity (#139)** – Timecode overlay configuration (`TimecodeOverlayConfig`), SMPTE burn-in rendering with anchor positions, scale, opacity, and custom start timecodes.
- [x] **M32.2: Image Watermark Overlay with Position, Scaling & Opacity (#140)** – Watermark configuration (`WatermarkOverlayConfig`), raster image blending, anchor positioning, relative scaling, and opacity controls.
- [x] **M32.3: Name Overlay & Broadcast Video Limiter (#141)** – Dailies name overlay (`NameOverlayConfig`) with prefix/suffix/source name; broadcast video limiter (`VideoLimiterConfig`) with IRE 100/103 clip levels and soft knee rolloff.
- [x] **M32.4: SDR Conform HDR Tone-Mapping (HLG/PQ to Rec.709) (#142)** – Extended Reinhard tone-mapping curve in `encodercraft-color` (`apply_sdr_conform`) with highlight preservation and target luminance scaling.
- [x] **M32.5: Source vs Output Compare View & Interactive Crop (#143)** – Inspector preview canvas supporting Source, Output, and Split Compare mode with interactive split slider; source frame crop margin controls (`CropConfig`).

## Milestone 33: Queue Automation, Watch Folder Depth & Preferences

Tracked under Milestone [M33 - Queue Automation, Watch Folder Depth & Preferences](https://github.com/el-j/encoderCraft/milestone/11).

- [x] **M33.1: Auto-Start Queue on Idle Timeout (#144)** – Mouse/keyboard activity tracker (`last_user_interaction`), idle duration detection, and automatic queue kick-off when idle timeout expires.
- [x] **M33.2: Automatic File Name Incrementing on Destination Collision (#145)** – Collision resolver (`resolve_unique_output_path`) appending `_1`, `_2`, etc. if output path exists; configurable in Preferences.
- [x] **M33.3: Watch Folder Multi-Target Output Routing & Archiving (#146)** – 1-to-N output preset targets (`targets`) per watch folder with dedicated subdirectories; automated source post-processing: `LeaveInPlace`, `MoveToProcessed (/Source/)`, `MoveToArchive (/Archive/YYYY-MM-DD)`, `DeleteSource`.
- [x] **M33.4: Completion Chime Audio Alert & Clean Exit Queue Pruning (#147)** – Non-blocking system audio notification (`play_completion_chime`) on queue completion; automatically clear completed jobs on clean application exit (`remove_finished_on_exit`).

## Milestone 34: Audio Channel Mapping & Broadcast MXF Profiles

Tracked under Milestone [M34 - Audio Channel Mapping & Broadcast MXF Profiles](https://github.com/el-j/encoderCraft/milestone/12).

- [x] **M34.1: Multichannel Audio Matrix Router & Channel Mapping (#148)** – Multichannel matrix router (`AudioChannelMapping`), track layouts (`AudioTrackLayout::DiscreteMono`, `StereoPairs`, `Surround51`, `Surround71`), interactive GUI routing grid in Audio tab, and pipeline routing execution (`apply_audio_matrix`).
- [x] **M34.2: Broadcast Delivery MXF Profiles (#149)** – Factory broadcast compliance presets for Sony XDCAM HD422 1080 (50 Mbps), Panasonic AVC-Intra 100 1080, DPP AS-11 UK HD Delivery (25p / EBU R128), and AMWA AS-10 Broadcast Shim in MXF OP-1a with 8-channel 24-bit 48 kHz PCM audio.

## Milestone 35: Source Properties, Quick Preset Switcher & Stitch Dialog

Tracked under Milestone [M35 - Source Properties, Quick Preset Switcher & Stitch Dialog](https://github.com/el-j/encoderCraft/milestone/13).

- [x] **M35.1: Source Properties Essence Inspection Modal Dialog (#160)** – Dedicated modal stream essence viewer (`SourcePropertiesDialog`, Cmd+I) inspecting file size, container format, video dimensions, pixel aspect ratio, frame rate, codec, bit depth, color space primaries/transfer/matrix/range, audio sample rate, channels, bit depth, duration, and timecode; includes one-click "Copy Information" clipboard export.
- [x] **M35.2: Inline Format and Preset Quick-Switch Popups in Queue Table (#161)** – Interactive in-place dropdown selectors directly in the queue table summary row for instant format and preset switching without entering the inspector modal, featuring container auto-extension sync and "Custom Export Settings..." link.
- [x] **M35.3: Interactive Stitch Clips Destination and Preset Dialog (#162)** – Dedicated sequence assembly dialog with clip order re-ordering (Up/Down), output path picker, preset selector, and expandable queue child clips display.

## Milestone 36: UI Table Column Locking, Spacing Precision & Theme Neutrality

Tracked under Milestone [M36 - UI Table Column Locking, Spacing Precision & Theme Neutrality](https://github.com/el-j/encoderCraft/milestone/14).

- [x] **M36.1: Strict Table Column Locking & Bounded Clipping (#164)** – Implemented `render_column_cell` with exact size allocation and clipping bounds, preventing long source file names or sibling chips from shifting downstream columns; added `test_render_column_cell_strict_bounds`.
- [x] **M36.2: Media Browser Standard Timestamps & Label Truncation (#165)** – Replaced relative date strings with formatted ISO timestamps (`YYYY-MM-DD HH:MM`) using `chrono`, added `.truncate()` across list view columns, and calibrated column widths.
- [x] **M36.3: Preset Browser Adaptive Column Widths & Tree Alignment (#166)** – Adaptive column width computation (`PresetColumnWidths`), internalized tree indentations inside the Name column, and aligned Format/Frame Size/Frame Rate/Target Rate columns across all rows.
- [x] **M36.4: Adobe Reference Neutral Greys & Test Config Isolation (#167)** – Authentic `Tokens::medium_dark()` palette matching Adobe reference screenshots with neutral grey chrome and safe fallback parsing.

## Milestone 37: Advanced Transforms, craft-libs Integration & Industry-Grade E2E Suite

Tracked under Milestone [M37 - Advanced Transforms, craft-libs Integration & Industry-Grade E2E Suite](https://github.com/el-j/encoderCraft/milestone/15).

- [x] **M37.1: Advanced Video Transforms: Flip, Deinterlace & Pixel Aspect Ratio Conform (#171)** – Added `FlipMode` (`Horizontal`, `Vertical`, `Both`), `DeinterlaceMode` (`TopFieldFirst`, `BottomFieldFirst`, `Bob`), and `PixelAspectRatioConform` (`Source`, `Square`, `Custom`) to `VideoTransform`; implemented SIMD-friendly packed pixel field interpolation and line-reversing operations; exposed controls in Video Tab.
- [x] **M37.2: Audio Lip-Sync Delay Offset Compensation (#172)** – Added `delay_ms: i32` to `AudioEncodeSettings` and implemented `apply_audio_delay` in `encodercraft-audio-dsp` with millisecond-exact zero-sample prepending on positive delays and head-trimming on negative advances; added interactive offset drag value (-5000ms to +5000ms) in Audio Tab.
- [x] **M37.3: Full Architecture, UI Design & craft-libs Integration Review (#173)** – Authored `docs/architecture-and-parity-audit.md` comparing encoderCraft against Adobe Media Encoder 2026, mapping out upstream extraction for `craft-media`, `craft-ui`, `craft-window`, `craft-menu`, `craft-cms`, and `craft-text`, and formalizing the transform pipeline execution sequence.
- [x] **M37.4: Exhaustive Industry-Grade End-to-End Integration Test Suite (#174)** – Created `crates/engine/tests/it/industry_e2e.rs` covering video transforms matrix, audio lip-sync delay offset and surround matrix routing, batch queue multi-target lifecycle and journal persistence, watch folder automation with settle-delay quiescence probing, and TCP IPC daemon dispatch.

## Milestone 38: Queue Batch Multi-Selection, UI ID Clash Fixes, In/Out Trimming & Audio Metadata

Tracked under Milestone [M38 - Queue Batch Multi-Selection, UI ID Clash Fixes, In/Out Trimming & Audio Metadata](https://github.com/el-j/encoderCraft/milestone/16).

- [x] **M38.1: UI ID Clash Resolution & Preset Browser Horizontal Overflow Fix (#176)** – Resolved egui ID clashes (ID 8457 and 5517) in Media Browser sidebar/content ScrollAreas and Preset Browser rows using explicit `id_salt` and `ui.push_id`; unified preset table header into two-dimensional scrolling container to prevent table blowout.
- [x] **M38.2: Multi-Item Queue Selection Batch Updates & Inline Dropdown Events (#177)** – Enabled simultaneous batch format and preset switching across all highlighted queue items upon modifying any selected item; replaced stale outer combo response checking with inner state comparison so dropdown selections immediately apply.
- [x] **M38.3: Native Multi-File Selection & Recursive Folder Queue Addition (#178)** – Removed restrictive extension filters from the native OS file picker allowing standard Shift/Command range and disjoint selections; added recursive folder scanner (`add_folder_recursive`) and `AppCommand::AddFolder` menu command.
- [x] **M38.4: Context-Aware Format Filtering & Essence Visual Badges (#179)** – Dynamically filtered format choices based on media stream essence kind (e.g. audio-only files only offer audio formats like WAV, FLAC, MP3, AAC, Ogg); added distinct color-coded chips (`[VID]`, `[AUD]`, `[IMG]`, `[DOC]`, `[3D]`, `[SEQ]`) to visually identify media types in queue table.
- [x] **M38.5: In/Out Point Trimming in Inspector & Preview Panel (#180)** – Connected "Set In", "Set Out", and "Reset Range" buttons in the Inspector preview section with live range labels; synchronized Preview Monitor transport marks (`[` Set In, `]` Set Out, `I` / `O` shortcuts) directly to queue job specifications.
- [x] **M38.6: Granular Rendering Preferences & Audio Metadata Tag Editor (#181)** – Added GPU/CPU renderer selection, parallel worker concurrency (1..=16), and GPU VRAM budget controls in Preferences dialog; expanded `XmpMetadata` with Title, Artist, Album, Track Number, Year, and Genre tags with live editing in the Inspector Metadata tab.

## Milestone 39: Ecosystem Codec Harvest: Audio, Cinema, GPU, 3D & Publications

Tracked under Milestone [M39 - Ecosystem Codec Harvest: Audio, Cinema, GPU, 3D & Publications](https://github.com/el-j/encoderCraft/milestone/17).

- [x] **M39.1: Pure-Rust MP3 & Ogg Vorbis Native Encoders (#183)** – Replace stub fallbacks with pure-Rust MPEG-1 Layer 3 (with ID3v2 headers) and Ogg Vorbis encoders (`execute_audio_mp3`, `execute_audio_ogg`).
- [x] **M39.2: Apple Core Audio Format (.caf) & Standalone Ogg Opus (.opus) (#184)** – 64-bit Apple CAF writer from `soundcraft-audio-io` and RFC 7845 standalone Ogg Opus container multiplexer.
- [x] **M39.3: GPU DirectDraw Surface (DDS), SMPTE DPX & JPEG XL (#185)** – Integrate `photocraft-codecs` for GPU textures (BC1–BC7/BC6H HDR), SMPTE 268M DPX film scans, and JPEG XL (.jxl).
- [x] **M39.4: Deep OpenEXR, Radiance HDR, DICOM & FITS (#186)** – Deep OpenEXR with Cryptomatte, Radiance HDR (.hdr), medical DICOM (.dcm), and astronomical FITS (.fits).
- [x] **M39.5: Autodesk FBX, Alembic (.abc) & Collada (.dae) 3D Interchange (#187)** – Binary USDC Crate 0.8.0 read/write (`craft-usd`), FBX ASCII+binary read (`craft-mesh`) and ASCII FBX 7.4 write, Alembic Ogawa read (`craft-mesh`), Collada DAE, and 3D Gaussian Splats (.splat). *(Note: binary FBX write, Alembic `.abc` write, and HDF5 Alembic read return `UnsupportedCodec`.)*
- [x] **M39.6: EPUB 3 Publications, PowerPoint PPTX & Lottie Animations (#188)** – Standards-compliant EPUB 3 packages, PowerPoint slide decks, Lottie vector animation JSON, and Windows Metafile (.wmf) exports.

## Milestone 40: Advanced Broadcast, Color & Delivery Paradigms (Novel Formats)

Tracked under Milestone [M40 - Advanced Broadcast, Color & Delivery Paradigms (Novel Formats)](https://github.com/el-j/encoderCraft/milestone/18).

- [x] **M40.1: 3D Look-Up Table (LUT) Transcoding & Baking Engine (#189)** – Bidirectional 1D/3D LUT conversion (.cube, .3dl, .look), tetrahedral interpolation, and direct transcode color baking.
- [x] **M40.2: Universal Subtitle & Closed Caption Transcoding Matrix (#190)** – Bidirectional matrix across SRT, WebVTT, SCC, SMPTE-TT/IMSC1, and ASS/SSA with framerate retiming.
- [x] **M40.3: Broadcast MPEG-TS Multiplexing & Apple Spatial Video (MV-HEVC) (#191)** – 188-byte MPEG-TS transport stream packetizer and stereoscopic MV-HEVC signaling in ISO BMFF.

## Milestone 41: Production Workflow, UI/UX Polish & Adobe Media Encoder Parity Fixes

Tracked under Milestone [M41 - Production Workflow, UI/UX Polish & Adobe Media Encoder Parity Fixes](https://github.com/el-j/encoderCraft/milestone/19).

- [x] **M41.1: Multi-Selection Batch Format & Preset Switching (#192)** – Update all highlighted queue items simultaneously with synchronized default presets and output extensions upon modifying any selected item.
- [x] **M41.2: Domain-Filtered Format Options (#193)** – Restrict format dropdowns strictly to candidate containers valid for the source media stream kind (no image/video options on audio sources).
- [x] **M41.3: Eliminate egui ID Clashes Across Panels & ScrollAreas (#194)** – Wrap dock panels in `ui.push_id(*panel, ...)` inside `EncoderDockContent::body` and assign unique explicit `id_salt` across scroll areas and comboboxes.
- [x] **M41.4: Shift+Click & Cmd+Click Multi-Selection in Media Browser (#195)** – Implement multi-file selection with range select (Shift) and toggle select (Cmd/Ctrl) in Media Browser list and thumbnail views.
- [x] **M41.5: Recursive Folder Ingestion & Batch Queueing (#196)** – Support adding folders directly to the queue with recursive traversal and automatic media stream classification.
- [x] **M41.6: Inline Format Dropdown Application & Instant UI Repaint (#197)** – Ensure inline format selection mutates job specs reliably and requests immediate frame repaint.
- [x] **M41.7: Set In / Set Out Range Synchronization (#198)** – Synchronize In/Out trim markers across Preview panel, Inspector modal, and pipeline transcoding engine for both video and audio.
- [x] **M41.8: Granular AME-Parity Preferences (#199)** – Tabbed Preferences dialog with granular GPU acceleration, CPU worker concurrency, memory quotas, and watch folder timing.
- [x] **M41.9: Official Audio Metadata Lookup & Editor (#200)** – Full audio metadata editor for ID3/Vorbis/RIFF tags with automated lookup from official sources (MusicBrainz/ISRC).
- [x] **M41.10: Distinctive Visual Media Kind Badges & Icons (#201)** – Render color-coded essence chips and distinctive icons (VID, AUD, IMG, DOC, 3D, SEQ) in the Queue Source column.
- [x] **M41.11: Preset Browser Layout Bounds & Scrolling Overflow Fix (#202)** – Keep table header fixed outside vertical scroll area and bound scrolling within available height without dock pane overflow.

## Milestone 42: Media Browser File Operations, Resizable Columns & Rich Thumbnail Previews

Tracked under Milestone [M42 - Media Browser File Operations, Resizable Columns & Rich Thumbnail Previews](https://github.com/el-j/encoderCraft/milestone/20).

- [x] **M42.1: File & Folder Operations in Media Browser (#216)** – Inline rename (`Cmd+R` / Enter), New Folder (`Cmd+Shift+N`), and file move operations.
- [x] **M42.2: Resizable Columns, Left-Aligned Names & Header Column Picker (#217)** – Interactive column divider resizing, left-aligned filenames in list view, and right-click column show/hide menu.
- [x] **M42.3: Rich Thumbnail View with Folder Cards & Format Badges (#218)** – Folder-styled cards, image/video thumbnail textures, audio waveforms, and corner format pills (`MP4`, `FLAC`, etc.).

## Milestone 43: Desktop Shell, Window Behavior & Settings Parity

Tracked under Milestone [M43 - Desktop Shell, Window Behavior & Settings Parity](https://github.com/el-j/encoderCraft/milestone/21).

- [x] **M43.1: Preset Browser Overscroll & Detached Item Popup Fix (#219)** – Fix detached floating preset labels bleeding outside dock boundaries and constrain tree to scroll area.
- [x] **M43.2: Resizable Settings Window Height & Hardware-Relevant Filtering (#220)** – Dynamic height resizing for preferences modal and filter accelerators by active host hardware.
- [x] **M43.3: Automatic Parent Directory Creation on State Journal Commit (#221)** – Prevent atomic journal I/O failure on parallelism and settings mutations by ensuring parent directory exists.
- [x] **M43.4: Window Maximize / Restore Toggle on Title Bar Double-Click (#222)** – Double-click on header bar toggles window maximize and restore across desktop platforms.

## Milestone 44: Universal Preview Engine for All Media Domains

Tracked under Milestone [M44 - Universal Preview Engine for All Media Domains](https://github.com/el-j/encoderCraft/milestone/22).

- [x] **M44.1: Universal Preview for Documents, Vector Graphics, 3D & Audio (#223)** – Render paginated document previews (DOCX, PDF, IDML, text), vector graphics (SVG, EPS, WMF), interactive 3D viewport (STL, OBJ, GLB, USDZ), and audio waveform scrubber in the Preview monitor.

## Milestone 45: Queue In/Out Display, Table Customization & 3D/Document Presets

Tracked under Milestone [M45 - Queue In/Out Display, Table Customization & 3D/Document Presets](https://github.com/el-j/encoderCraft/milestone/23).

- [x] **M45.1: Queue In/Out Point & Trimmed Duration Display (#224)** – Display In mark, Out mark, and trimmed length directly in queue rows; add right-click column show/hide selector to queue table header.
- [x] **M45.2: 3D Conversion Pipeline Audit & STEP/STP CAD Ingestion (#225)** – Ensure robust transcode across all 3D mesh formats (STL, OBJ, GLB, USDZ) and add ISO 10303 STEP/STP solid CAD ingestion.
- [x] **M45.3: Document & Publishing Conversion Presets (#226)** – Built-in factory presets for DOCX to Markdown, DOCX to HTML, PDF to PNG sequence, Markdown to PDF, and Document to EPUB 3.

## Proposed Milestone 46: User-Installable Codec Providers

Open GitHub issues and milestones were reviewed on 2026-11-13. GitHub currently marks M39–M45 open; M39–M41 are documented as complete in this repository, while M42–M45 contain the current format, preview, and queue work. No pre-existing open issue or milestone defines a general runtime provider API. Adjacent docs do contemplate a specific optional system-FFmpeg subprocess bridge ([format matrix](docs/file-format-matrix.md), [plan-draft-00](docs/plan-draft-00.md), and the implementation risk table), but not provider manifests, multi-provider discovery, lifecycle controls, or a reusable protocol. GitHub [milestone M46](https://github.com/el-j/encoderCraft/milestone/24) and its nine scoped issues (#251–#259) now track the broader follow-on work without replacing or reprioritizing existing milestones.

- **Goal:** Let users install compatible codecs absent from a release without rebuilding encoderCraft.
- **Proposed design:** Local, versioned provider manifests and explicitly enabled, out-of-process workers; keep shipped codecs in-process and unchanged.
- **Tasks & Status:** [M46.1–M46.9](https://github.com/el-j/encoderCraft/milestone/24) cover the threat model/API (ADR 0002 completed), manifest/discovery schema and validation (`crates/core/src/provider.rs` completed), runtime registry & non-shadowing resolution (`crates/engine/src/provider/registry.rs` completed), worker protocol, supervision, video vertical slice, audio/decode support, command/CLI/GUI management, and conformance/packaging/documentation.
- **Scope guardrails:** No in-process Rust dynamic-library ABI, marketplace, auto-download, auto-enable, arbitrary engine replacement, or bundled third-party providers in v1. An enabled provider runs with the user's permissions; subprocess execution is not a security sandbox.
- **Plan:** [docs/codec-plugin-system-plan.md](docs/codec-plugin-system-plan.md) contains the detailed architecture proposal, task definitions, completion gate, and open risks.

## Milestone 47: Export Settings Parity: Audio Configuration, Stream Toggles, Cropping & Multi-Format Controls

Tracked under Milestone [M47 - Export Settings Parity: Audio Configuration, Stream Toggles, Cropping & Multi-Format Controls](https://github.com/el-j/encoderCraft/milestone/25) addressing issues [#260](https://github.com/el-j/encoderCraft/issues/260) and [#265](https://github.com/el-j/encoderCraft/issues/265)–[#271](https://github.com/el-j/encoderCraft/issues/271).

- [x] **M47.1: Master Stream Export Toggles ([#265](https://github.com/el-j/encoderCraft/issues/265))** – Implemented `export_video` and `export_audio` master stream toggles with container capability gating and automatic tab filtering for audio-only, video-only, and mixed deliverables.
- [x] **M47.2: Pre-Scale Source Raster Cropping ([#266](https://github.com/el-j/encoderCraft/issues/266))** – True subregion raster extraction in `FrameScaler` (`scale_cropped_into`) prior to scaling and aspect conform, eliminating black padding bars.
- [x] **M47.3: Interactive Preview Monitor Crop Tool ([#267](https://github.com/el-j/encoderCraft/issues/267))** – Interactive on-monitor crop box with translucent mask, rule-of-thirds grid, corner drag handles, and aspect ratio constraint presets (1:1, 4:3, 16:9, 9:16, 2.39:1, Custom).
- [x] **M47.4: Dynamic Interactive Audio Parameters & Persistence ([#268](https://github.com/el-j/encoderCraft/issues/268))** – Fully interactive audio codec selection from container capabilities, sample rate, channel layout, bitrate, bit depth (16/24/32-bit), and lip-sync delay with immediate persistence to job targets.
- [x] **M47.5: Multi-Format Audio-Only Pipeline Support ([#269](https://github.com/el-j/encoderCraft/issues/269))** – Direct export of audio-only streams into MP4/M4A and MKV/WebM containers from video, audio, or DAW sources.
- [x] **M47.6: Still Image & Advanced Video Rate Controls ([#270](https://github.com/el-j/encoderCraft/issues/270))** – Still image quality slider (1-100), GOP distance, consecutive B-frames, codec profile selection, and pixel format depth options.
- [x] **M47.7: Queue & Preset Synchronization ([#271](https://github.com/el-j/encoderCraft/issues/271))** – Synchronized stream capabilities and presets when container formats are changed across the queue panel and inspector.

## Milestone 48: Universal Media Conversion Integrity, Real Codec Conformance & Desktop Shell Polish

Tracked under Milestone [M48 - Universal Media Conversion Integrity, Real Codec Conformance & Desktop Shell Polish](https://github.com/el-j/encoderCraft/milestone/26) addressing issues [#275](https://github.com/el-j/encoderCraft/issues/275)–[#281](https://github.com/el-j/encoderCraft/issues/281).

- [x] **M48.1: Robust DOCX Ingestion & Guaranteed PDF/X-4 Output ([#275](https://github.com/el-j/encoderCraft/issues/275))** – Tolerates non-fatal styling warnings in `designcraft_textimport` and provides direct OpenXML fallback parsing from `word/document.xml`, guaranteeing genuine multi-page PDF/X-4, Markdown, and HTML conversions.
- [x] **M48.2: Real Zip-Package Content Extraction (EPUB & PPTX) ([#276](https://github.com/el-j/encoderCraft/issues/276))** – Replaced stub placeholder text with genuine content extraction for EPUB chapters (`html_to_text`) and PowerPoint slide XML paragraphs (`<a:p>` / `<a:t>`), plus robust `list_zip_entries` helper.
- [x] **M48.3: Queue Duplication Counter & Overwrite Collision Protection ([#277](https://github.com/el-j/encoderCraft/issues/277))** – Automatic unique numeric suffix incrementing (`_1`, `_2`) when duplicating jobs or output targets, destination collision warning banners in queue panel, and one-click auto-renaming.
- [x] **M48.4: Preset Browser Overscroll & Dock Boundary Constraining ([#278](https://github.com/el-j/encoderCraft/issues/278))** – Fixed floating/detached buttons during overscrolling by enforcing `ui.set_clip_rect` and row visibility culling (`ui.is_rect_visible`).
- [x] **M48.5: Media Browser Polish: Left-Aligned Filenames & Resizable Headers ([#279](https://github.com/el-j/encoderCraft/issues/279))** – Fixed column divider misalignment between header and row cells by synchronizing `cols.name` with `settings.name`, drawing clear divider guide lines, and strictly left-aligning filename cells.
- [x] **M48.6: Window Maximize / Restore on Header Double-Click ([#280](https://github.com/el-j/encoderCraft/issues/280))** – Protected egui's double-click pointer state in `titlebar::drag_area` so double-clicking anywhere on the top menu bar or header bar toggles window maximize and restore across desktop platforms.
- [x] **M48.7: Upstream craft-libs Codec Ecosystem Expansion & End-to-End Tests ([#281](https://github.com/el-j/encoderCraft/issues/281))** – Eliminated dummy fallback projects in motion and timeline project executors in favor of typed errors, added comprehensive integration tests for DOCX, EPUB, and PPTX conversions in `presets_conformance.rs`.

## Milestone 49: v0.1.0 First Stable Release Readiness & Final Gap Closure

Tracked under Milestone [M49 - v0.1.0 First Stable Release Readiness & Final Gap Closure](https://github.com/el-j/encoderCraft/milestone/27) addressing issues [#1](https://github.com/el-j/encoderCraft/issues/1) and [#283](https://github.com/el-j/encoderCraft/issues/283)–[#286](https://github.com/el-j/encoderCraft/issues/286).

- [x] **M49.1: Sibling App Job Ingestion Listener & Headless Rendering ([#1](https://github.com/el-j/encoderCraft/issues/1))** – Production Unix domain socket and TCP daemon endpoints for seamless zero-copy batch job submission from FilmCraft, EffectCraft, SoundCraft, DesignCraft, and CadCraft.
- [x] **M49.2: Synchronized Preview Monitor Audio Controls ([#283](https://github.com/el-j/encoderCraft/issues/283))** – Integrated real-time volume slider (0.0 to 1.0) and instant mute/unmute toggle in the preview monitor transport toolbar.
- [x] **M49.3: Workspace Version Bump to 0.1.0 Stable & Release Packaging Verification ([#284](https://github.com/el-j/encoderCraft/issues/284))** – Promoted entire workspace to official 0.1.0 stable release and verified package build metadata and smoke test harnesses.
- [x] **M49.4: Parity Documentation Refresh & Cross-Repository Project Linking ([#285](https://github.com/el-j/encoderCraft/issues/285))** – Complete refresh of README, ROADMAP, target app parity, and implementation milestones.
- [x] **M49.5: Multi-Platform Release Smoke & Zero-Panic Stress Verification Gate ([#286](https://github.com/el-j/encoderCraft/issues/286))** – Full clean-room audit, xtask CI validation (>300 tests passed, strict layering, clippy clean).

## Milestone 50: Production Blackbox Codec Matrix, Column Drag Ergonomics & Ingestion Integrity

Tracked under Milestone [M50 - Production Blackbox Codec Matrix, Column Drag Ergonomics & Ingestion Integrity](https://github.com/el-j/encoderCraft/milestone/28) addressing issues [#300](https://github.com/el-j/encoderCraft/issues/300)–[#304](https://github.com/el-j/encoderCraft/issues/304).

- [x] **M50.1: Draggable resizable column divider handles in Queue Window ([#300](https://github.com/el-j/encoderCraft/issues/300))** – Added custom `QueueColumnSettings` with draggable right-edge divider handles, `ResizeColumn` cursor feedback, hover highlighting, and width persistence.
- [x] **M50.2: Draggable column dividers and left-aligned preset names in Preset Browser ([#301](https://github.com/el-j/encoderCraft/issues/301))** – Added resizable column headers to the preset browser and replaced centered buttons with left-aligned row layouts matching desktop conventions.
- [x] **M50.3: Robust visual preview rendering for still images and multi-page PDFs ([#302](https://github.com/el-j/encoderCraft/issues/302))** – Integrated high-fidelity PDF page rasterization into GPU textures with egui repaint triggers and interactive scrubbing across document pages.
- [x] **M50.4: Preset selection container & file extension synchronization with PDF multi-format rasterization ([#303](https://github.com/el-j/encoderCraft/issues/303))** – Synchronized preset dropdowns with target container, export flags, codec settings, and output file extension (`.jpg`, `.tif`, etc.), routing all still image formats through the universal PDF renderer.
- [x] **M50.5: Comprehensive blackbox codec-to-codec conversion matrix test suite ([#304](https://github.com/el-j/encoderCraft/issues/304))** – Comprehensive end-to-end blackbox test suite covering video-to-video, audio-to-audio, PDF-to-images/markdown, vector graphics, still image conversion, and 3D spatial mesh conversion with synthetic verification.

## Milestone 51: Universal Format Presets, Complete Preview Monitor Coverage & Upstream Codec Parity

Tracked under Milestone [M51 - Universal Format Presets, Complete Preview Monitor Coverage & Upstream Codec Parity](https://github.com/el-j/encoderCraft/milestone/29) addressing issues [#307](https://github.com/el-j/encoderCraft/issues/307)–[#311](https://github.com/el-j/encoderCraft/issues/311).

- [x] **M51.1: Universal Preset Expansion across all 62 container formats and media domains ([#307](https://github.com/el-j/encoderCraft/issues/307))** – Added factory presets for all container formats (MKV, WebM, GIF, CAF, Opus, DPX, JXL, DDS, DICOM, FITS, EPS, AI, Lottie, USDC, FBX, Alembic, Collada, Splat, PPTX, DOCX, HTML, IDML, PSD, PSB, DXF, DWG, HPGL, and ArtCraft native containers), bringing total system presets to 73.
- [x] **M51.2: Universal CAD & Technical Blueprint Preview Engine in Preview Monitor ([#308](https://github.com/el-j/encoderCraft/issues/308))** – Implemented universal CAD reader and stream synthesizer rendering 2D vector CAD entities (DXF, DWG, HPGL, CadCraft) with interactive preview.
- [x] **M51.3: Layered Graphics (PSD/PSB/PhotoCraft) & Motion Project Preview in Monitor ([#309](https://github.com/el-j/encoderCraft/issues/309))** – Added composite RGBA raster decoding for layered images (PSD, PSB, PhotoCraft) and motion/timeline project inspection.
- [x] **M51.4: High-Fidelity Multi-Page Document Page Previews (DOCX, PPTX, EPUB, Markdown) ([#310](https://github.com/el-j/encoderCraft/issues/310))** – Implemented document page extraction and raster generation for PDF, DOCX, PPTX, EPUB, and Markdown, allowing multi-format still exports (JPEG, PNG, WebP, TIFF).
- [x] **M51.5: End-to-End Blackbox Codec Matrix Conformance for all newly added Presets ([#311](https://github.com/el-j/encoderCraft/issues/311))** – Blackbox synthetic test suite (`test_universal_conversions_e2e.rs`) and user interaction suite (`test_user_interaction_suite.rs`) verifying all presets, column resizing, left-aligned preset tables, and UI controls.

## Milestone 52: Upstream craft-libs Codec Consolidation & Advanced AME Parity

Tracked under Milestone [M52 - Upstream craft-libs Codec Consolidation & Advanced AME Parity](https://github.com/el-j/encoderCraft/milestone/30) addressing issues [#330](https://github.com/el-j/encoderCraft/issues/330)–[#336](https://github.com/el-j/encoderCraft/issues/336).

- [x] **M52.1: Unified craft-video Migration & New Video Codecs (APV, MPEG-2, MPEG-4 Part 2, FFV1) ([#330](https://github.com/el-j/encoderCraft/issues/330))** – Replace fragmented video codec crates with canonical `craft-video`, adding clean-room APV (RFC 9924), MPEG-2 (H.262), MPEG-4 Part 2, and FFV1 (RFC 9043) decoders and encoders with presets and UI inspector options.
- [x] **M52.2: Broadcast Audio Codec Expansion (Dolby Digital AC-3 / E-AC-3, Apple Lossless ALAC, QOA) ([#331](https://github.com/el-j/encoderCraft/issues/331))** – Ingest `craft-audio` features `ac3-encode`, `eac3-encode`, `alac-encode`, and `qoa`, exposing multi-channel AC-3 (5.1 surround), E-AC-3, and ALAC in inspector audio settings.
- [x] **M52.3: Native AVI & MXF Muxer Consolidation via craft-media ([#332](https://github.com/el-j/encoderCraft/issues/332))** – Replace local AVI and MXF bridges with canonical `craft-media` pure-Rust AVI demuxer/muxer (`craft_media::avi`), MXF partition writer (`craft_media::mxf`), and MPEG Systems demuxer (`craft_media::mpegts`).
- [x] **M52.4: Comprehensive Captions & Subtitles Engine via craft-captions ([#333](https://github.com/el-j/encoderCraft/issues/333))** – Implement sidecar caption file exports (SRT, VTT, SCC, MCC, STL, TTML), embedded CEA-608 / CEA-708 closed captions, and burn-in subtitle overlays synchronized with the Inspector Captions tab.
- [x] **M52.5: Color Management & HDR Gain Map Pipeline via craft-cms & craft-gainmap ([#334](https://github.com/el-j/encoderCraft/issues/334))** – Add ICC v2/v4 color profile parsing and evaluation (with black-point compensation) via `craft-cms` and ISO 21496-1 HDR gain map tone mapping via `craft-gainmap`.
- [x] **M52.6: Editorial Timeline & Project Interchange via craft-timeline & craft-aaf ([#335](https://github.com/el-j/encoderCraft/issues/335))** – Integrate CMX 3600 EDL, Final Cut Pro 7 XML, and OpenTimelineIO (OTIO) JSON via `craft-timeline`, and AAF (Edit Protocol) & OMF 2.0 with embedded PCM audio essence via `craft-aaf`.
- [x] **M52.7: End-to-End Blackbox Codec Matrix & Conformance Test Suite for Upstream Codecs ([#336](https://github.com/el-j/encoderCraft/issues/336))** – Synthetic test suite validating roundtrip transcode integrity, format bitstreams, metadata preservation, and GUI parameter sync across all newly added upstream codecs.

## Milestone 53: ArtCraft Ecosystem Consolidation & Shared Infrastructure Alignment

Tracked under Milestone [M53 - ArtCraft Ecosystem Consolidation & Shared Infrastructure Alignment](https://github.com/el-j/encoderCraft/milestone/31) addressing issues [#360](https://github.com/el-j/encoderCraft/issues/360)–[#363](https://github.com/el-j/encoderCraft/issues/363).

- [x] **M53.1: Deleted Sibling Audio/Image Crate Migration & Unified `craft-libs` Pin ([#360](https://github.com/el-j/encoderCraft/issues/360))** – Replaced `filmcraft-aac`, `filmcraft-opus`, `effectcraft-opusenc`, `soundcraft-audio-io`, `soundcraft-dsp`, and `photocraft-codecs` with canonical `craft-audio`, `craft-audio-dsp`, and `craft-image-codecs`, removing `photocraft`, `soundcraft`, and `effectcraft` from `Cargo.lock`, pinning all `storytold/craft-libs` dependencies to a single commit (`fab45709`), and adding the `symphonia-bundle-flac` / `craft-video` dev-profile overrides.
- [x] **M53.2: Migrate `designcraft` & `texturecraft` Bridges to `craft-libs` ([#361](https://github.com/el-j/encoderCraft/issues/361))** – Migrated `designcraft-textimport` onto `craft-docx` + `craft-wordmodel` and `texturecraft-formats`/`texturecraft-geom` onto `craft-mesh`, `craft-usd`, and `craft-zip` (plus unused `filmcraft-time` cleanup in `crates/pipeline`), removing `designcraft`, `texturecraft`, and `craft-libs#92d392cf` from `Cargo.lock`.
- [x] **M53.3: Adopt Shared ArtCraft App Infrastructure ([#362](https://github.com/el-j/encoderCraft/issues/362))** – Integrated `craft-mcp-server` (`crates/mcp`), bounded `craft-jsonrpc` line framing (`crates/ipc`), `craft-docpath` job path validation (`crates/core`), and `craft-update` in-app updater (`crates/ui-egui`).
- [x] **M53.4: GitHub Workflows & Workspace Hygiene Parity ([#363](https://github.com/el-j/encoderCraft/issues/363))** – Added `.github/workflows/house-rules.yml` + `craft-agents` rules block in `AGENTS.md`, aligned `egui` features (`monochrome_emoji_fonts`) and `storytold/egui.git` `[patch.crates-io]` entries, and updated `craft-fonts-ref` across CI/release workflows.

## Known Issues (alpha.1, tracked above)

- Queue ran one job per Start click, video output was empty or 24 s long, images were grey and the preview was blank (fixed on main, ships in alpha.2).
- The interface layout differs from the reference encoder (Resolved in M31).
