# Spec: Chalkcam (virtual camera with live annotations)

> Document version: 1.1 (2026-12-02), English translation of 1.0.
> Audience: the AI agents that will implement the project, and Felipe as reviewer.
> This document is self-contained. When something is not specified here, follow the "Rules for agents" section (§14) and record the decision in `docs/decisions.md`.

---

## 1. Goal

A desktop application written in Rust that:

1. reads the real webcam;
2. lets the user draw and annotate on top of the video in real time (pen, arrows, text, colors, thickness, eraser, clear, undo/redo);
3. publishes the resulting video (camera + annotations) as a **virtual camera**, which shows up as a regular webcam in Google Meet, Microsoft Teams (web/PWA) and any other app that uses V4L2.

There is no server, no backend and no other application language. Everything is Rust. The only native dependencies are system libraries accessed through Rust bindings (GTK4, GStreamer) and the `v4l2loopback` kernel module.

## 2. Scope

### 2.1 In v1

- **Linux** only (X11 and Wayland, including Hyprland and GNOME).
- Virtual output through **v4l2loopback**.
- One input camera at a time, chosen by the user.
- Configurable output resolution: 640×480, 1280×720 (default) and 1920×1080, at 30 fps.
- GTK4 control window with a preview of the composited video and a drawing area.
- Tools: freehand pen, arrow, text, eraser (per object).
- Color palette, thickness, clear all, undo/redo, show/hide annotations.
- Keyboard shortcuts.
- Output continuity: the virtual camera never stops emitting frames while the app is open, even if the real webcam drops.
- Preferences persisted in a TOML file.
- Headless mode (`--headless`) for testing and diagnostics.

### 2.2 Out of v1 (future milestones, §12)

- Windows (Media Foundation Virtual Camera or DirectShow).
- macOS (CoreMediaIO Camera Extension).
- Output through a PipeWire video node.
- Per-pixel eraser, shapes (rectangle, ellipse), highlighter, pen pressure.
- Preview mirroring, freeze frame, whiteboard background, recording to file.
- Audio (the app does not touch audio).

## 3. Glossary

| Term | Meaning |
|---|---|
| Frame | One video image (RGBA8, premultiplied). |
| Scene | The set of annotations visible at a given moment, with undo/redo history. Domain aggregate. |
| Element | One annotation: stroke, arrow or text. |
| Shape in progress | Element being drawn (the user has not released the mouse yet). |
| Normalized coordinate | Point with `x` and `y` in `[0.0, 1.0]`, relative to the output frame. `(0,0)` is the top-left corner. |
| Video source | Input port for frames (real webcam or test source). |
| Virtual output | Output port for frames (v4l2loopback or fake). |
| Clock | Port that provides the time and "sleep until", so tests can use a fake clock. |

## 4. Functional requirements

Each requirement has an ID to be cited in commits, tests and acceptance criteria.

### Camera and output

- **FR-01** List available cameras, excluding v4l2loopback devices.
- **FR-02** List available v4l2loopback devices as output targets.
- **FR-03** Select the input camera and switch cameras without restarting the app. The output keeps emitting during the switch.
- **FR-04** Select the output resolution (640×480, 1280×720, 1920×1080). Changing resolution may reopen the output; the scene is preserved because it uses normalized coordinates.
- **FR-05** When the app opens, the virtual output starts emitting immediately (with the placeholder frame if the camera has not opened yet), so the device shows up in Meet/Teams.
- **FR-06** If the camera fails or is disconnected, the output switches to a **placeholder frame** (dark gray background with the text "Camera unavailable") with the annotations on top, and the app retries opening the camera every 2 s.
- **FR-07** If no v4l2loopback device exists, the UI shows a message with the command to load the module (§10.2). The app never runs `sudo` or `modprobe`.

### Annotation

- **FR-10** Pen: draw a freehand stroke by dragging with the primary mouse button, touchpad or stylus.
- **FR-11** Arrow: dragging defines start and end; during the drag the arrow is shown provisionally.
- **FR-12** Text: clicking opens a text field (popover) at that position; Enter confirms, Esc cancels. One line per element in v1.
- **FR-13** Per-object eraser: while dragging with the eraser, every element touched by the cursor (radius of 1.5% of the frame height) is removed. All removals from a single drag form a single undo operation.
- **FR-14** Colors: fixed palette of 8 colors (red `#E53935`, orange `#FB8C00`, yellow `#FDD835`, green `#43A047`, blue `#1E88E5`, purple `#8E24AA`, white `#FFFFFF`, black `#000000`). Default: red.
- **FR-15** Thickness: slider with levels 1 to 10. The level maps to a thickness normalized by frame height: `thickness = 0.002 + level * 0.003` (level 3 is the default). Text uses `size = 0.03 + level * 0.006` of the height.
- **FR-16** Clear all: removes every element. It is undoable.
- **FR-17** Undo/redo: history of up to 200 operations. A new operation after undo discards the redo stack.
- **FR-18** Show/hide annotations: toggles visibility without deleting anything. Not recorded in history.
- **FR-19** The right mouse button or Esc during a drag cancels the shape in progress.

### Interface

- **FR-20** Main window: toolbar at the top (tools, colors, thickness, undo, redo, clear, visibility), preview in the center and status bar at the bottom (camera, output, input fps, output fps, internal latency).
- **FR-21** The preview shows exactly what is being published to the virtual output (composited frame), scaled to fit the window while keeping the aspect ratio (letterbox).
- **FR-22** Shortcuts: `P` pen, `A` arrow, `T` text, `E` eraser, `1`–`8` colors, `[` and `]` decrease/increase thickness, `Ctrl+Z` undo, `Ctrl+Shift+Z` and `Ctrl+Y` redo, `Ctrl+Delete` clear, `H` show/hide. Single-key shortcuts do not fire while the text field has focus.
- **FR-23** Settings dialog: camera, output device, resolution.

### Configuration and command line

- **FR-30** Preferences saved in `$XDG_CONFIG_HOME/chalkcam/config.toml` (via the `directories` crate): camera, output, resolution, initial color and thickness. A missing or invalid file produces defaults and a log warning, never a fatal error.
- **FR-31** CLI (`clap`):
  - `chalkcam` opens the UI.
  - `--list-devices` prints cameras and outputs and exits.
  - `--camera <path>`, `--output <path>`, `--resolution <WxH>` override the configuration.
  - `--test-source` uses the built-in test source instead of the webcam.
  - `--headless` runs only the pipeline (useful with `--demo`, which draws a fixed arrow and text) until SIGINT/SIGTERM.

## 5. Non-functional requirements

- **NFR-01 Frame rate:** the output emits a steady 30 fps (mean deviation < 1 fps measured over 60 s) at 1280×720 on an ordinary laptop (4 cores, 2018+).
- **NFR-02 Internal latency:** from receiving a camera frame to handing it to the output, p95 < 40 ms at 1280×720. Latency is measured and shown in the status bar.
- **NFR-03 Continuity:** the output never goes more than 100 ms without emitting a frame while the app is open, including during camera switches, camera disconnects and UI load.
- **NFR-04 Thread isolation:** no blocking operation runs on the UI thread. UI slowness does not affect the output; camera slowness affects neither the UI nor the output.
- **NFR-05 Memory:** stable usage (no growth) after 30 min of use. Frame buffers are reused (pool), not allocated per frame on the hot path.
- **NFR-06 CPU:** < 25% of one core at 1280×720 without annotations (reference, not blocking).
- **NFR-07 Shutdown:** closing the window or SIGINT stops all threads in under 1 s and releases the devices.
- **NFR-08 Code quality:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass at every milestone. No `unsafe` outside adapters, and every `unsafe` has a `// SAFETY:` comment.
- **NFR-09 Testability:** domain and application are testable without GTK, GStreamer or hardware, using port fakes.
- **NFR-10 Observability:** logs via `tracing`; level controlled by `RUST_LOG`. State events (camera opened/lost, output opened/error) are always logged at `info`/`warn`.
- **NFR-11 Toolchain:** stable Rust **1.92 or newer** (MSRV required by `gtk4` 0.11 and `gstreamer` 0.25). Edition 2024.

## 6. Crates and versions

Versions checked on crates.io on 2026-12-02. Pin with `^` (Cargo default) and commit `Cargo.lock`.

| Crate | Version | Use | Notes |
|---|---|---|---|
| `gtk4` | 0.11.5 | UI | Enable feature `v4_12`. Uses `glib`/`cairo` 0.22. |
| `gstreamer` | 0.25.4 | Capture and output | Enable feature `v1_22`. Uses `glib` 0.22, compatible with `gtk4` 0.11. |
| `gstreamer-app` | 0.25.2 | `appsink`/`appsrc` | |
| `gstreamer-video` | 0.25.4 | `VideoInfo`, video caps | |
| `tiny-skia` | 0.12.0 | Annotation rasterization | Pure Rust, `Send`, draws straight onto the RGBA buffer. |
| `fontdue` | 0.9.5 | Glyph rasterization for text | Embedded font (§8.5). |
| `crossbeam-channel` | 0.5.17 | Channels between core threads | |
| `async-channel` | 2.5.0 | Core → UI channels | Received with `glib::spawn_future_local`. |
| `v4l` | 0.14.0 | Only `VIDIOC_QUERYCAP` to detect the `v4l2 loopback` driver | Latest release is from 2023, but the ioctl API is stable; minimal use, isolated in the adapter. |
| `thiserror` | 2.0.x | Typed errors in domain/application | |
| `anyhow` | 1.0.x | Errors in the binary only | |
| `tracing` / `tracing-subscriber` | 0.1.44 / 0.3.23 | Logging | `tracing-subscriber` with feature `env-filter`. |
| `serde` / `toml` | 1.0.x / 1.2.x | Preferences | |
| `directories` | 6.0.0 | XDG config path | |
| `clap` | 4.6.x | CLI | Feature `derive`. |
| `ctrlc` or `signal-hook` | current | SIGINT/SIGTERM in `--headless` mode | Agent's choice; record it in `docs/decisions.md`. |

**Capture decision: GStreamer, not nokhwa.** `nokhwa` 0.10.11 is still published, but its Linux path relies on the `v4l` backend and its own MJPEG/YUYV decoding. GStreamer already handles format negotiation, MJPEG decoding, color conversion and scaling, and the same framework covers the output (`v4l2sink`). This cuts custom code and keeps a single multimedia framework. The `VideoSource` port allows adding a `nokhwa` adapter later for comparison.

**UI decision: plain `gtk4`.** `relm4` 0.11 is compatible (`gtk4` ^0.11.2), but adds an abstraction layer. v1 uses `gtk4` directly; `libadwaita` is not needed.

**Do not use** `gst-plugin-gtk4` (`gtk4paintablesink`) in v1: the preview shows the frame already composited by the core, which does not go through GStreamer.

## 7. Architecture

### 7.1 Hexagonal view

```mermaid
flowchart LR
    UI["GTK4 UI<br/>(driving adapter)"]

    subgraph APP["application"]
        CC["CameraControl<br/>(facade)"]
        PL["Pipeline<br/>capture / compositing / output threads"]
        subgraph PORTS["Ports (traits)"]
            VS[[VideoSource]]
            VO[[VirtualOutput]]
            CK[[Clock]]
            RS[[Rasterizer]]
            DD[[DeviceDiscovery]]
            PR[[PreferencesRepository]]
        end
        CC --> PL
    end

    subgraph DOM["domain"]
        SC["Scene (aggregate)<br/>Element, Style, AnnotationCommand, Frame"]
    end

    subgraph ADP["adapters (driven)"]
        GS["GstreamerSource<br/>TestSource"]
        GO["V4l2GstreamerOutput<br/>FakeOutput (tests)"]
        SY["SystemClock<br/>FakeClock (tests)"]
        TS["TinySkiaRasterizer<br/>NullRasterizer (tests)"]
        VD["V4l2DeviceDiscovery"]
        TP["TomlPreferences"]
    end

    UI --> CC
    PL --> SC
    PL --> VS & VO & CK & RS
    UI --> DD & PR
    GS -. implements .-> VS
    GO -. implements .-> VO
    SY -. implements .-> CK
    TS -. implements .-> RS
    VD -. implements .-> DD
    TP -. implements .-> PR
```

Crate dependency graph:

```mermaid
flowchart RL
    APPL["application"] --> DOMN["domain"]
    AGST["adapters-gst"] --> APPL
    AREN["adapters-render"] --> APPL
    ASYS["adapters-system"] --> APPL
    BIN["app (binary)"] --> AGST & AREN & ASYS
```

- **domain**: pure types, no I/O, no threads, no dependencies beyond `thiserror`.
- **application**: ports (traits), pipeline and thread orchestration, facade for the UI. Depends only on the domain, `crossbeam-channel`, `async-channel`, `tracing`, `thiserror`.
- **adapters**: concrete port implementations (GStreamer, v4l, tiny-skia, TOML, system clock).
- **app** (binary): GTK4 UI and composition root (creates adapters and injects them into the application).

Dependency rule: `domain` ← `application` ← `adapters-*` ← `app`. No internal crate imports a crate to its right.

### 7.2 Workspace

```
chalkcam/
├── Cargo.toml                     # [workspace], [workspace.dependencies], edition 2024, rust-version = "1.92"
├── rust-toolchain.toml            # channel = "stable"
├── docs/
│   ├── decisions.md               # decision log (short ADRs)
│   └── linux-setup.md             # packages and v4l2loopback
├── assets/fonts/                  # NotoSans-Regular.ttf + OFL.txt
├── crates/
│   ├── domain/
│   │   └── src/{lib.rs, geometry.rs, style.rs, element.rs, scene.rs, command.rs, frame.rs, time.rs, errors.rs}
│   ├── application/
│   │   └── src/{lib.rs, ports.rs, pipeline/{mod.rs, capture.rs, compositing.rs, output.rs, mailbox.rs, pool.rs, metrics.rs},
│   │            control.rs, events.rs, placeholder_frame.rs, preferences.rs}
│   │   └── src/testing/ (fakes behind the "fakes" feature: FakeClock, FakeSource, FakeOutput, NullRasterizer)
│   ├── adapters-gst/
│   │   └── src/{lib.rs, source.rs, v4l2_output.rs, discovery.rs, test_source.rs}
│   ├── adapters-render/
│   │   └── src/{lib.rs, tinyskia.rs, text.rs}
│   ├── adapters-system/
│   │   └── src/{lib.rs, clock.rs, toml_preferences.rs}
│   └── app/
│       └── src/{main.rs, cli.rs, composition_root.rs, ui/{mod.rs, window.rs, toolbar.rs, drawing_area.rs,
│                 mapping.rs, status.rs, settings.rs, shortcuts.rs}}
└── .github/workflows/ci.yml       # fmt, clippy, test (domain and application; adapters with GStreamer installed)
```

`test_source.rs` (pure-Rust pattern generator: color bars + frame counter) may live in `application/testing` if it does not depend on GStreamer. Prefer pure Rust so it runs in CI without GStreamer.

### 7.3 Threads and data flow

```mermaid
flowchart LR
    CAM(["Webcam<br/>/dev/videoN"]) --> CAP

    subgraph T1["CAPTURE thread"]
        CAP["source.next_frame(500 ms)<br/>reopen every 2 s on error"]
    end

    MB[("Mailbox&lt;Frame&gt;<br/>latest value, size 1")]

    subgraph T2["COMPOSITING thread (30 fps clock)"]
        C1["1. drain UI commands → Scene"]
        C2["2. take newest camera frame<br/>(or repeat last / placeholder)"]
        C3["3. copy into a pool buffer"]
        C4["4. rasterizer.draw(buf, scene)"]
        C5["5. send to output and preview"]
        C6["6. update metrics"]
        C1 --> C2 --> C3 --> C4 --> C5 --> C6
    end

    CH[["crossbeam bounded(2)<br/>try_send, drop if full"]]

    subgraph T3["OUTPUT thread"]
        OUT["output.write()<br/>return buffer to pool"]
    end

    LOOP(["v4l2loopback<br/>/dev/video10"])

    subgraph UIT["UI (GTK main thread)"]
        UI["GTK4 window"]
    end

    CAP --> MB --> C2
    C5 --> CH --> OUT --> LOOP
    UI -- "AnnotationCommand<br/>(crossbeam unbounded)" --> C1
    C5 -- "Arc&lt;Frame&gt; preview<br/>(async bounded(1))" --> UI
    C6 -- "Event<br/>(async channel)" --> UI
    LOOP --> MEET(["Meet / Teams"])
```

Sequence of one tick while the user draws:

```mermaid
sequenceDiagram
    participant UI as GTK UI
    participant CMP as Compositing thread
    participant CAP as Capture thread
    participant OUT as Output thread
    CAP->>CMP: put(frame) in Mailbox
    UI->>CMP: UpdateShape{point}
    Note over CMP: tick (every 33.3 ms)
    CMP->>CMP: Scene.apply(commands)
    CMP->>CMP: copy base frame + rasterizer.draw
    CMP->>OUT: composited frame (try_send)
    CMP-->>UI: preview Arc<Frame> (try_send)
    OUT->>OUT: v4l2sink push_buffer
```

1. **Capture**: loop calling `VideoSource::next_frame`. Each frame goes into a **latest-value mailbox** (`Mailbox<Frame>`: `Mutex<Option<Frame>>`; `put` replaces the previous one and returns the replaced frame to the pool). On error it emits `Event::CameraLost`, closes the source, waits 2 s (via `Clock`) and retries. Control commands (switch camera, stop) arrive on their own `crossbeam_channel`.
2. **Compositing**: owns the `Scene`. Fixed-deadline loop: `next = next + period`; `clock.sleep_until(next)`. If it falls behind by more than one period, it jumps to `now + period` (no bursts). Keeps `last_base: Frame` (last camera frame or the placeholder). If the camera has not delivered a new frame for more than 1 s, it uses the placeholder frame (FR-06).
3. **Output**: receives composited frames through `crossbeam_channel::bounded(2)`. Compositing uses `try_send`; if full, it drops the newest frame and increments the `output_dropped_frames` metric. Write errors produce `Event::OutputError` and a reopen attempt every 2 s.
4. **Preview**: compositing sends `Arc<Frame>` to the UI through `async_channel::bounded(1)` with `try_send` (dropped if full). The UI turns it into a `gdk::MemoryTexture` (`MemoryFormat::R8g8b8a8Premultiplied`) and shows it in a `gtk::Picture`.

Shutdown: `CameraControl::stop()` sends `Stop` to the three threads (or closes the channels) and `join`s them with a total deadline of 1 s (NFR-07).

### 7.4 Internal frame format

- RGBA8 premultiplied, `stride = width * 4`, no padding. Since the camera is opaque, premultiplied and straight alpha are identical for the base.
- The rasterizer draws directly into the buffer (`tiny_skia::PixmapMut::from_bytes`), with no extra copy.
- Buffer pool (`FramePool`) with an initial capacity of 6 frames at the current size; frames of a different size are discarded when returned to the pool.

## 8. Contracts (interfaces)

The snippets below are **contracts**, not implementation. Names, signatures and semantics must be respected; internal details are free.

### 8.1 Domain

```rust
// time.rs — independent of std::time::Instant, so a fake clock is possible
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(pub std::time::Duration); // since the clock's "epoch"

// geometry.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedPoint { pub x: f32, pub y: f32 } // constructor clamps to [0,1]

// style.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style { pub color: Color, pub thickness_level: u8 /* 1..=10 */ }
impl Style {
    pub fn normalized_thickness(&self) -> f32; // FR-15
    pub fn normalized_text_size(&self) -> f32;
}

// element.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(pub u64);
pub enum Tool { Pen, Arrow, Text, Eraser }
pub struct Stroke { pub points: Vec<NormalizedPoint>, pub style: Style }
pub struct Arrow  { pub start: NormalizedPoint, pub end: NormalizedPoint, pub style: Style }
pub struct Text   { pub position: NormalizedPoint, pub content: String, pub style: Style }
pub enum Element { Stroke(Stroke), Arrow(Arrow), Text(Text) }
impl Element {
    /// Distance (normalized by height) from the point to the element; used by the eraser.
    pub fn distance_to(&self, p: NormalizedPoint, aspect_ratio: f32 /* width/height */) -> f32;
}

// command.rs — everything the UI can ask of the scene
pub enum AnnotationCommand {
    BeginShape { tool: Tool, point: NormalizedPoint, style: Style }, // Pen, Arrow, Eraser
    UpdateShape { point: NormalizedPoint },
    FinishShape,
    CancelShape,
    AddText { position: NormalizedPoint, content: String, style: Style },
    Clear,
    Undo,
    Redo,
    ToggleVisibility,
}

// scene.rs — aggregate
pub struct Scene { /* elements ordered by id, undo/redo stacks, shape in progress, visible, aspect ratio */ }
impl Scene {
    pub fn new(aspect_ratio: f32) -> Self;
    pub fn apply(&mut self, command: AnnotationCommand) -> Result<(), SceneError>;
    pub fn visible_elements(&self) -> impl Iterator<Item = &Element>; // includes shape in progress; empty if hidden
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn set_aspect_ratio(&mut self, aspect_ratio: f32);
}
```

`Scene` rules:

- History operations: `Add(id, Element)`, `Remove(Vec<(id, Element)>)`, `Clear(Vec<(id, Element)>)`. Undo applies the inverse.
- `BeginShape` while a shape is in progress: finishes the previous one implicitly.
- `UpdateShape` with the pen ignores points closer than 0.002 (normalized) to the last point.
- A stroke with 1 point becomes a dot (circle) when finished. An arrow whose start and end are closer than 0.01 is discarded.
- `Eraser`: `BeginShape`/`UpdateShape` provisionally remove the elements hit; `FinishShape` records a single `Remove`; `CancelShape` restores them.
- `AddText` with empty or whitespace-only content is ignored.
- `Clear` on an empty scene records no operation.
- History limited to 200 operations (drops the oldest).
- `ToggleVisibility` is not recorded in history.

```rust
// frame.rs
pub struct VideoFormat { pub width: u32, pub height: u32, pub fps: u32 }
pub struct Frame {
    pub format: VideoFormat,
    pub data: Vec<u8>,           // RGBA8 premultiplied, len == width*height*4
    pub sequence: u64,
    pub captured_at: Instant,    // for latency measurement
}
```

### 8.2 Ports (`application` crate)

```rust
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
    fn sleep_until(&self, target: Instant); // returns immediately if target <= now
}

pub trait VideoSource: Send {
    /// Opens the source already converting to RGBA in the requested format (scaling included).
    fn open(&mut self, format: VideoFormat) -> Result<(), SourceError>;
    /// Blocks up to `max_wait`. Fills `target` (a buffer from the pool).
    /// Ok(true) = new frame; Ok(false) = nothing in the period (not an error).
    fn next_frame(&mut self, max_wait: std::time::Duration, target: &mut Frame)
        -> Result<bool, SourceError>;
    fn close(&mut self);
}

pub trait VirtualOutput: Send {
    fn open(&mut self, format: VideoFormat) -> Result<(), OutputError>;
    fn write(&mut self, frame: &Frame) -> Result<(), OutputError>;
    fn close(&mut self);
}

pub trait Rasterizer: Send {
    /// Draws `scene.visible_elements()` on top of `frame`, converting normalized coordinates to pixels.
    fn draw(&mut self, frame: &mut Frame, scene: &Scene);
    /// Draws a centered message (used for the placeholder frame).
    fn draw_notice(&mut self, frame: &mut Frame, text: &str);
}

pub struct Device { pub path: String /* /dev/videoN */, pub name: String }
pub trait DeviceDiscovery {
    fn cameras(&self) -> Result<Vec<Device>, DiscoveryError>;          // excludes loopback
    fn virtual_outputs(&self) -> Result<Vec<Device>, DiscoveryError>;  // loopback only
}

pub trait PreferencesRepository: Send {
    fn load(&self) -> Preferences; // never fails: defaults + warning
    fn save(&self, p: &Preferences) -> Result<(), PreferencesError>;
}
```

Source and output factories are injected as closures (`Box<dyn Fn(&str) -> Box<dyn VideoSource> + Send>`), so that switching cameras (FR-03) creates a new source without the application knowing about GStreamer.

### 8.3 Facade for the UI

```rust
pub struct CameraControl { /* thread handles and channels */ }
impl CameraControl {
    pub fn start(deps: Dependencies, config: PipelineConfig) -> Result<Self, StartError>;
    pub fn send(&self, command: AnnotationCommand);         // non-blocking
    pub fn switch_camera(&self, path: String);              // non-blocking
    pub fn switch_format(&self, format: VideoFormat);       // non-blocking
    pub fn events(&self) -> async_channel::Receiver<Event>;
    pub fn preview(&self) -> async_channel::Receiver<std::sync::Arc<Frame>>;
    pub fn stop(self);                                      // join with a 1 s deadline
}

pub enum Event {
    CameraOpened { path: String },
    CameraLost { reason: String },
    OutputOpened { path: String },
    OutputError { reason: String },
    SceneState { can_undo: bool, can_redo: bool, visible: bool },
    Metrics { input_fps: f32, output_fps: f32, latency_p95_ms: f32, dropped: u64 }, // once per second
}
```

### 8.4 GStreamer adapters

**Source** (`GstreamerSource`), pipeline:

```
v4l2src device=<path> ! decodebin ! videoconvert ! videoscale add-borders=true
  ! video/x-raw,format=RGBA,width=<W>,height=<H>,pixel-aspect-ratio=1/1
  ! appsink name=sink max-buffers=1 drop=true sync=false
```

- `next_frame` uses `AppSink::try_pull_sample(timeout)` and copies the mapped buffer into the `target` from the pool (respecting the `VideoFrame` stride, which may have padding).
- Bus errors (`gst::MessageView::Error`) and `EOS` become `SourceError`.
- Do not use `videorate`: output pacing is the compositing thread's job.

**Output** (`V4l2GstreamerOutput`), pipeline:

```
appsrc name=src is-live=true format=time do-timestamp=true
  caps=video/x-raw,format=RGBA,width=<W>,height=<H>,framerate=30/1
  ! videoconvert ! video/x-raw,format=YUY2 ! v4l2sink device=<path> sync=false
```

- YUY2 is the format with the best Chrome/Chromium compatibility (Meet and Teams web). Keep `I420` as an alternative configurable in code (a constant), not exposed in the UI.
- `write` copies the frame into a `gst::Buffer` (reusing a `gst::BufferPool` if possible) and calls `push_buffer`.

**Discovery** (`V4l2DeviceDiscovery`): enumerates `/dev/video*`, uses `v4l::Device::new` + `query_caps()`; driver `"v4l2 loopback"` is a virtual output; devices with the `VIDEO_CAPTURE` capability and another driver are cameras. The name comes from `caps.card`. Acceptable alternative: `gst::DeviceMonitor` filtered by `Video/Source`, as long as the loopback criterion is the driver.

### 8.5 Rasterizer (`tiny-skia` + `fontdue`)

- Conversion: `px = x * width`, `py = y * height`; thickness in px = `normalized_thickness * height`.
- Stroke: `PathBuilder` with quadratic curves through midpoints (smoothing), `LineCap::Round`, `LineJoin::Round`, anti-aliasing on.
- Arrow: line + filled triangular head; head length = `max(4 * thickness_px, 0.02 * height)`, 28° spread on each side.
- Text: `fontdue` with embedded `NotoSans-Regular.ttf` (`include_bytes!`, OFL license copied to `assets/fonts/OFL.txt`). For legibility on any background, draw a 2 px outline in black (or white if the text is black) before the fill. Glyph cache keyed by (character, size).
- Placeholder frame: fill `#202124`, `draw_notice("Camera unavailable")` in white.

### 8.6 GTK4 UI (driving adapter)

- `gtk::Application` with id `io.github.feliperodrigues05.Chalkcam` (adjustable).
- Central area: `gtk::Overlay` with a `gtk::Picture` (`content-fit = Contain`) and, on top, a transparent `gtk::DrawingArea` that receives `GestureDrag` (primary button), `GestureClick` (secondary button to cancel, click for text) and `EventControllerKey`.
- `ui/mapping.rs` holds the pure (tested) function that converts widget coordinates into a `NormalizedPoint`:
  - `scale = min(widget_w / frame_w, widget_h / frame_h)`;
  - `offset_x = (widget_w - frame_w*scale)/2`, same for y;
  - `x = (wx - offset_x) / (frame_w*scale)`, same for y;
  - points outside the video area: ignored when starting a drag; clamped during a drag.
- Preview and events received with `glib::spawn_future_local` reading the `async_channel::Receiver`s.
- Undo/redo buttons enabled according to `Event::SceneState`.
- Text: `gtk::Popover` with a `gtk::Entry` pointing at the clicked position.
- Closing the window calls `CameraControl::stop()` and saves preferences.

## 9. Main flows

**F1. Startup**
1. `main` reads CLI and preferences, initializes `tracing`, `gst::init()`.
2. Discovers virtual outputs. If there are none: the UI shows the notice (FR-07) and the pipeline runs without output (preview only).
3. Creates adapters and calls `CameraControl::start`.
4. The output thread opens the device; compositing starts emitting the placeholder frame within ≤ 200 ms.
5. The capture thread opens the camera; when the first frame arrives, preview and output switch to the camera.

**F2. Drawing a stroke**
1. `GestureDrag::drag-begin` → `mapping` → `send(BeginShape{Pen, p, style})`.
2. `drag-update` → `send(UpdateShape{p})` on every event.
3. `drag-end` → `send(FinishShape)`.
4. Compositing drains the commands on the next tick, and the stroke appears in output and preview in the same frame.

**F3. Camera disconnected**
1. `next_frame` returns an error → `Event::CameraLost` → capture closes the source and schedules a retry in 2 s.
2. After 1 s without a new frame, compositing switches the base to the placeholder frame. Output stays at 30 fps.
3. Successful reopen → `Event::CameraOpened` → base goes back to the camera.

**F4. Resolution change**
1. UI calls `switch_format`.
2. Compositing updates `Scene::set_aspect_ratio`, rebuilds the pool, tells the output to reopen with the new format and the capture to reopen the source. During the switch, compositing emits the placeholder at the new size.

**F5. Shutdown**: window closed or SIGINT → `stop()` → threads receive `Stop`, close their adapters (GStreamer pipelines to `Null`) → `join` → process exits with code 0.

## 10. Linux environment

### 10.1 System packages (document in `docs/linux-setup.md`)

| Distro | Packages |
|---|---|
| Arch | `gtk4 gstreamer gst-plugins-base gst-plugins-good v4l2loopback-dkms linux-headers` |
| Debian/Ubuntu | `libgtk-4-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-plugins-good v4l2loopback-dkms v4l2loopback-utils` |
| Fedora | `gtk4-devel gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-good` + `akmod-v4l2loopback` (RPM Fusion) |

Minimum versions: GTK 4.12, GStreamer 1.22.

### 10.2 v4l2loopback

```
sudo modprobe v4l2loopback devices=1 video_nr=10 card_label="Chalkcam" exclusive_caps=1
```

- `exclusive_caps=1` is required for Chrome/Chromium to list the device as a camera.
- With `exclusive_caps=1`, the device only shows up as a camera once a producer starts writing. Hence FR-05: the output emits from the start.
- Persistence: `/etc/modules-load.d/v4l2loopback.conf` containing `v4l2loopback`, and `/etc/modprobe.d/v4l2loopback.conf` containing `options v4l2loopback devices=1 video_nr=10 card_label="Chalkcam" exclusive_caps=1`.
- Secure Boot may require signing the DKMS module; document the warning, do not automate it.
- Meet mirrors the self-view for the person broadcasting, so text looks reversed only in the self-view. Other participants see it correctly. Document this in the README.

## 11. Test strategy

| Layer | What | How |
|---|---|---|
| Domain | All `Scene` rules (§8.1), `Style`, `distance_to` | Pure unit tests. Target ≥ 90% line coverage in the domain. |
| Application | 30 fps pacing, last-frame repetition, placeholder after 1 s, drops with slow output, shutdown in < 1 s, command ordering | `FakeClock` (advances time manually), `FakeSource` (scripted frames/errors), `FakeOutput` (records sequence and timestamps), `NullRasterizer`. No GTK/GStreamer. |
| Render | Stroke, arrow and text draw the expected pixels | 200×100 black frame; check pixel colors at key coordinates (center of the colored stroke, distant region untouched). No binary reference images. |
| UI mapping | Widget → normalized conversion with horizontal and vertical letterbox | Unit tests of the pure function. |
| GStreamer | Source and output | `videotestsrc` instead of `v4l2src` and `fakesink`/`appsink` instead of `v4l2sink` (alternative constructor `with_test_pipeline`). Mark `#[ignore]` if GStreamer is unavailable; CI installs GStreamer and runs them. |
| Real integration | Write to `/dev/video10` and read back with `v4l2src` | `#[ignore]`, run manually with the module loaded. |

Manual acceptance test (record in `docs/acceptance-v1.md` with date and result): Meet on Chrome/Chromium and Teams web, "Chalkcam" selected, draw with every tool, undo/redo, unplug the USB webcam and plug it back in.

## 12. Incremental milestones

Each milestone ends with the project compiling, CI green and a verifiable demo. Do not start a milestone before the previous one's criteria are met.

### M0. Skeleton
- Workspace, empty crates with the dependencies from §6, `rust-toolchain.toml`, CI (fmt, clippy, test), `docs/decisions.md`, `docs/linux-setup.md`.
- **Acceptance:** `cargo build` and CI green; `chalkcam --help` works.

### M1. Domain
- Types from §8.1, complete `Scene` with history, eraser and visibility.
- **Acceptance:** tests covering every rule listed in §8.1; FR-13, FR-16, FR-17, FR-18, FR-19 verified at domain level.

### M2. Pipeline core with fakes
- Ports (§8.2), `Mailbox`, `FramePool`, three threads, `CameraControl`, `Event`, metrics, placeholder frame (with `NullRasterizer` only filling the color).
- Pure-Rust `TestSource` and `SystemClock`.
- **Acceptance:** tests with `FakeClock` prove: 30 frames per simulated second; frame repeated when the source stalls; placeholder after 1 s; drops counted when the output is slow; `stop()` in < 1 s. NFR-03 and NFR-04 covered by tests.

### M3. Rasterization
- `TinySkiaRasterizer` with smoothed stroke, arrow and dot; `draw_notice` and text with `fontdue`.
- **Acceptance:** pixel tests from §11; a simple benchmark (`cargo bench` or an `#[ignore]` test) shows drawing 50 strokes of 100 points at 1280×720 in < 8 ms.

### M4. GStreamer and virtual camera (no UI)
- `GstreamerSource`, `V4l2GstreamerOutput`, `V4l2DeviceDiscovery`, `--list-devices`, `--headless --demo`.
- **Acceptance:** with the module loaded, `chalkcam --headless --demo` makes "Chalkcam" show up in Meet with the webcam plus a fixed arrow and text; `gst-launch-1.0 v4l2src device=/dev/video10 ! fpsdisplaysink` shows ~30 fps; FR-01, FR-02, FR-05, FR-06 and NFR-01 verified.

### M5. GTK4 UI
- Window, toolbar, preview, pen and arrow drawing, eraser, colors, thickness, undo/redo, clear, visibility, shortcuts, status bar, settings dialog, camera and resolution switching.
- **Acceptance:** FR-03, FR-04, FR-10, FR-11, FR-13 to FR-23 verified manually; mapping tests passing; NFR-02 visible in the status bar with p95 < 40 ms.

### M6. Text, preferences and polish (closes v1)
- Text tool (FR-12), TOML preferences (FR-30), full CLI (FR-31), missing v4l2loopback notice (FR-07), README with instructions and limitations.
- **Acceptance:** full §13 checklist run and recorded in `docs/acceptance-v1.md`.

### Future milestones (out of v1, direction only)

- **M7. PipeWire output (Linux):** `PipeWireOutput` adapter with `pipewire-rs` creating a `Video/Source` node, for apps that use the camera portal. Same `VirtualOutput` port.
- **M8. Windows:** the `VideoSource` port can use GStreamer (`mfvideosrc`) or `nokhwa` (`input-msmf`). For output, the recommended path is the **Media Foundation Virtual Camera** (`MFCreateVirtualCamera`, Windows 11), which requires implementing a COM *media source* in a registered DLL (feasible in Rust with the `windows` crate and `#[implement]`), with the app passing frames through shared memory. DirectShow is the Windows 10 alternative, but Media Foundation–based apps may not see it.
- **M9. macOS:** **CoreMediaIO Camera Extension** (macOS 12.3+). Requires an app bundle containing a signed and notarized System Extension with specific entitlements. The core stays in Rust; packaging and the extension's entry point will likely need a thin Swift layer or `objc2` (validate first). The app sends frames to the extension through the extension's *sink stream*.
- **Others:** per-pixel eraser, shapes, highlighter, pen pressure (`GestureStylus`), preview mirroring, freeze frame, whiteboard, `nokhwa` adapter for comparison.

## 13. v1 acceptance criteria

- [ ] With `v4l2loopback` loaded, "Chalkcam" shows up in Google Meet (Chrome/Chromium) and Microsoft Teams web, and another participant sees the webcam with the annotations.
- [ ] Pen, arrow, text and eraser work with mouse and touchpad; the result appears in the output on the next frame.
- [ ] Undo/redo, clear and show/hide work from the buttons and the shortcuts.
- [ ] The 8 colors and 10 thickness levels work and are remembered between runs.
- [ ] Switching camera and resolution does not drop the virtual camera in Meet (at most a brief freeze) and preserves the annotations.
- [ ] Unplugging the webcam shows "Camera unavailable" in the output without dropping the call; plugging it back in restores the image within 4 s.
- [ ] Status bar shows output fps between 29 and 31 and p95 latency < 40 ms at 1280×720.
- [ ] Without v4l2loopback, the app opens, shows the preview and the notice with the install command.
- [ ] Closing the app exits in < 1 s; the device is released (Meet shows the camera as unavailable).
- [ ] 30 min of continuous use with no noticeable memory growth (`ps`/`htop`).
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` green.

## 14. Rules for agents

1. Implement one milestone at a time, in the order of §12. Each milestone in its own branch and PR, listing the FR/NFR covered in the description.
2. Respect the dependency rule in §7.1. The domain imports nothing from GTK, GStreamer, tiny-skia or `std::thread`.
3. Respect the contracts in §8. If they must change, update this spec in the same PR and record the reason in `docs/decisions.md`.
4. Every new business rule comes with a test. Application tests use fakes; never a real `sleep` in a unit test.
5. No `unwrap()`/`expect()` on the threads' hot path; errors become an `Event` and a log line. `expect` is fine during startup with a clear message.
6. Do not add dependencies outside §6 without recording them in `docs/decisions.md` (name, version, reason, rejected alternative).
7. Before pinning a new crate version, confirm on crates.io that it is compatible with `glib` 0.22 (the `gtk4` 0.11 + `gstreamer` 0.25 pair depends on it).
8. All identifiers, file names, comments, logs and UI text in English, as in this document.
9. When something is ambiguous, pick the simplest option that meets the acceptance criteria and document it.
