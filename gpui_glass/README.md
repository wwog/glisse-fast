# GPUI Glass

A GPUI 0.3.0 port of **GLISSE** — the liquid-glass component language — focused on
its **static material** and its **rubber / spring interaction physics**, without
pretending GPUI has a backdrop filter.

```
gpui_glass/
├── crates/
│   ├── glass_theme/        light/dark tokens, material recipes, button variants
│   ├── glass_texture/      deterministic grain / frost / radial-light textures
│   ├── glass_render/       path geometry + the fixed six-layer paint stack + texture cache
│   ├── rubber_physics/     pure springs, dead zone, rubber band, anchor stretch, snapping
│   ├── liquid_interaction/ press / drag / long-press / scrub / sheet state machines
│   └── liquid_components/  the component set on top of those layers
└── apps/demo/              Aurora demo, plus headless visual acceptance harnesses
```

## What this is

* GLISSE's **static glass appearance**: tint film, frosted grain, edge light,
  inner shade, outer shadow, capsule/rounded-rect SDF-style silhouettes, and
  light/dark palettes transcribed from GLISSE's `styles.css`.
* GLISSE's **interaction feel**: 1.04 press overshoot, 90 ms rise / 260 ms
  release, pointer-following press light, 3 pt dead zone, anchor stretch,
  rubber-band resistance, 50 pt saturation, spring release, velocity snapping,
  drag selection and scroll-style snapping.
* The component set: the public GLISSE components plus the extended controls,
  navigation surfaces, overlays and pickers (mapping below).

## What this is **not**

**GPUI 0.3.0 has no public element-level `backdropFilter` and does not expose a
way to sample the already-painted pixels beneath an element.** This crate does
not use any fork's `backdrop_blur` / `backdrop_filter`, does not modify the GPUI
renderer, and does not claim native backdrop blur.

Consequently this first version **does not implement real background sampling,
real background blur, or refractive displacement**. The `blur` / `frost`
parameters only shape the painted film and grain. There is no backdrop data in
the render pipeline to bend. If official GPUI support for sampling the backdrop
arrives, the material layers in `glass_render` are the single extension point;
the physics and component layers do not need to change.

The visual target is GLISSE's **static** glass. The displacement-map SVG lens
pipeline is out of scope by design; the lenses here are painted optical cues
(magnified track bands, bright rims, a static chromatic edge), not sampled
refraction.

## Run

```sh
cd gpui_glass

# Native demo (macOS/Windows/Linux; macOS uses runtime Metal shaders)
cargo run -p gpui_glass_demo

# Tests: springs, dead zone, rubber band, stretch, press, snap, gestures
cargo test --workspace

# Headless render: writes dark/light PNGs (no window server needed)
cargo run -p gpui_glass_demo --example visual

# Headless interaction states: menu, sheet, dialog, button pull, tab drag
cargo run -p gpui_glass_demo --example states
```

The workspace pins `gpui_platform` with `runtime_shaders` and `font-kit` so a
machine without the Metal command-line toolchain still builds, and so text is
shaped with the system font stack.

## Web / phone demo (official GPUI WASM)

The same demo builds for the browser with the official `gpui_platform_web`
backend (WebGPU, with an automatic WebGL2 fallback). It is responsive below
760 px, bundles Inter Regular/SemiBold + Noto Sans Symbols 2, and supports real touch
through GPUI's `TouchDragEvent` / `LongPressEvent` path.

```sh
cd gpui_glass/apps/demo

# release WASM + wasm-bindgen + wasm-opt, then Brotli/gzip static serving
./build_web.sh
node serve_web.mjs            # http://0.0.0.0:8080

# public quick tunnel (no Cloudflare account needed)
cloudflared tunnel --url http://127.0.0.1:8080
```

The release WASM is about 8.6 MB raw, 3.7 MB gzip and 2.7 MB Brotli.
`serve_web.mjs` prefers gzip because Cloudflare Quick Tunnel forwards gzip but
strips origin Brotli; it keeps hashed WASM/JS immutable and marks `index.html`
no-cache. Touch drags use GPUI's `TouchDragEvent`, not synthetic mouse-only
gestures; selection settles from the last moved sample and pre-release velocity.
Quick Tunnel URLs are temporary and have no uptime guarantee; use a named
tunnel for anything longer-lived.

### Reference screen and the web comparison

The gallery is a component tour. To compare against the real GLISSE web app,
there is a second route that reconstructs the mobile **Inspector** screen from
`wwog.github.io/glisse-fast` at its own 430 × 775 viewport:

```
/?screen=reference          the reconstructed Plan / Performance / Environment screen
/compare.html               wipe between the real capture and the live port
```

`compare.html` overlays the 430 × 775 reference PNG with the GPUI screen in a
scaled iframe. A range input wipes between them, and the mode buttons switch to
GLISSE, GPUI or the split view. Both sides are kept at 430 × 775 and scaled
together, so the split lines up even on a 390 pt phone.

The capture was taken while **Changes** was held. The rebuild starts the same
toolbar with the lens open (`preview_lift(1.0)`); the first tap/press settles it
to the normal resting thumb. The capture and rebuild use the Inspector's real
type scale — 9.5 pt section labels, 11.5 pt checklist rows, 11 pt control
labels, an 8 pt HUD readout, 13 pt section corners and 52 pt toolbar — rather
than the larger gallery defaults.

Differences that remain are the documented limits: the live GLISSE screen
refracts a real backdrop, while this port paints a film; the toolbar glyphs are
Unicode approximations of GLISSE's SVG icons; and the browser port uses Inter
rather than SF Pro (sizes/widths are matched, not the outlines).

## Architecture

### `glass_theme`

Every value is taken from GLISSE's CSS custom properties: `glass`,
`field_glass`, `edge`, `drop`, `highlight`, `selection`, `fill`, `on`,
`segment_*`, `sidebar_glass`, etc. `Theme::light()` / `Theme::dark()` are exact
Rust transcriptions; button variants get their own `GlassRecipe`:

| variant | face | rim | label |
| --- | --- | --- | --- |
| glass | field glass | field rim | foreground |
| filled | accent @ 0.96 | white 0.45 | white |
| tinted | tint @ 0.48 | tint-lightened 0.55 | tint / foreground |
| destructive | red @ 0.90 | white 0.38 | white |

`Glass`, `GlassSurface`, and `GlassPanel` expose GLISSE's static knobs:

```rust
let card = Glass::new(&theme)
    .radius(22.0)
    .blur(14.0)          // frost-film strength only
    .bezel(1.15)         // lit-rim width
    .thickness(1.3)      // inner-shade depth
    .zoom(1.04)          // static magnifier cue
    .rim_saturation(1.25)
    .padding(14.0)
    .child(content);
```

### `glass_texture`

Pure CPU generation, no dependencies. Because there is no backdrop blur to
soften the page, card surfaces are drawn at a compensating 0.96 opacity and
the grain is kept near 1.5% alpha, so wallpaper gradients do not read through
as dirty blobs:

* deterministic hash/value-noise **grain** for any size, with light/dark and
  strength buckets;
* a reusable gaussian **press light** (windowed to zero at the sprite edge);
* a sheen band for static specular use.

`TextureKey` hashes every pixel-changing input. `glass_render` keeps the
resulting `gpui::RenderImage` in a thread-local cache and only looks it up on
subsequent frames — pointer movement never regenerates a texture.

### `glass_render`

Custom `canvas(prepaint, paint)` drawing. A path is built from the stable layout
bounds, then every vertex **and Bézier control point** is transformed by the
current `StretchGeometry`:

```
drop shadow → tint film → press light → cached grain → inner shade
→ top highlight → edge gradient → static chromatic edge
```

Static shadows use GPUI's blurred rounded-quad drop/inset primitives
(`Window::paint_drop_shadows` / `paint_inset_shadows`), not a stack of offset
paths. Only a pulled (non-quad) silhouette falls back to a single subtle path
pass. Filled and destructive buttons keep GLISSE's neutral field shadow and
rim; only their fill and label carry colour. Live-lifted lenses use the same
blurred shadow with the `lens_drop` colour.

The path deformation is the only geometry change; layout boxes, labels, hit
targets and child layout never move. `glass_element_capturing` records the
laid-out bounds for pointer math.

### `rubber_physics`

Pure math, no GPUI:

* analytic under-/critically-/over-damped springs;
* `press`: target 1.04 with a 4 % overshoot, 90 ms rise, critically damped
  260 ms release, pointer-following 1/6-exposure glow that freezes on release;
* `apply_dead_zone`: 3 pt;
* `rubber_band(d) = 0.5 * d / (1 + d / 100)`, asymptote 50 pt;
* `anchor_stretch`: `intensity 0.8`, `squash 0.22`, `translation_damping 0.15`,
  `bounciness 0.2`; saturated displacement becomes a fraction of the local
  half-size, capped at 1;
* the deformation pivots at the point the hand pressed (`anchor_stretch_at`);
  the label/content follows the material's damped centre, while the layout
  box and hit target stay fixed;
* surfaces ≥ 160 dp use one-fifth strain, a 2 dp total extension cap, less
  squash, and keep their horizontal/vertical spine; compact controls stretch
  diagonally;
* `snap_index`: 0.16 s velocity projection, 420 pt/s decisive-flick threshold,
  6 pt hysteresis;
* `rubber_beyond`: resistance outside a range, never loses an overlay.

The tests in this crate are the physics acceptance suite (15 tests), including
the exact press overshoot, critical release, asymptotes, large-surface cap and
snap behavior.

### `liquid_interaction`

GPUI-free gesture state machines:

* `DragGesture` — slop, direction-preserving dead zone, release velocity;
* `LongPress` — 350 ms default, 8 pt slop, one-shot firing;
* `StretchGesture` — size + drag → geometry, release spring preserving velocity;
* `MenuScrub` — row hit testing + rubbered highlight-plate position;
* `SelectionDrag` — nearest slot + velocity snap;
* `SheetDrag` — distance/velocity dismissal and snap points.

### `liquid_components`

Components only compose the layers above.

| GLISSE / public component | GPUI type |
| --- | --- |
| Button | `GlassButton` |
| Glass | `Glass` (alias of `GlassPanel` with optics builders) |
| Switch | `GlassSwitch` |
| Slider | `GlassSlider` |
| SegmentedControl | `GlassSegmentedControl` |
| TabBar | `GlassTabBar` |
| Menu | `GlassMenu` |
| Input | `GlassInput` |
| SearchField | `GlassSearchField` (= `GlassInput::search`) |
| Checkbox | `GlassCheckbox` |
| RadioGroup | `GlassRadio` |
| Stepper | `GlassStepper` |
| Progress | `GlassProgressBar`, `GlassProgressRing` |
| Spinner | `GlassSpinner` / `GlassActivityIndicator` |
| Dialog / Modal / AlertDialog | `GlassDialog`, `GlassModal`, `GlassAlertDialog`, `glass_alert_dialog` |
| Sheet | `GlassSheet` |
| Toast | `GlassToast` |
| Popover / Tooltip | `GlassPopover`, `GlassTooltip` |
| ContextMenu | `GlassContextMenu` |
| Combobox / Select | `GlassCombobox` / `GlassSelect` (alias of `GlassMenu`) |
| ScrollArea | `GlassScrollArea` |
| Sidebar | `GlassSidebar` |
| Toolbar | `GlassToolbar` |
| NavigationBar / BackButton | `GlassNavigationBar`, `GlassBackButton` |
| ListSection / ListTile | `GlassListSection`, `GlassListTile` |
| Dock | `GlassDock` |
| Chip / Badge / PageIndicator | `GlassChip`, `GlassBadge`, `GlassPageIndicator` |
| ButtonGroup | `GlassButtonGroup` |
| RangeSlider | `GlassRangeSlider` |
| Knob / Rating | `GlassKnob`, `GlassRating` |
| Picker / DatePicker / TimePicker / Calendar | `GlassPicker`, `GlassDatePicker`, `GlassTimePicker`, `GlassCalendar` |
| ColorSwatches | `GlassColorSwatches` |

The aliases are deliberate: a Select is the same trigger + frosted card + rows
as a Menu; a Modal is the same card as a Dialog. Where GLISSE's API differs only
in naming, this port shares one implementation rather than forking the look.

Layout knobs added for app chrome that GLISSE's own pages use: segmented
controls take `height`, `icons`, `selected_color` and a screenshot-only
`preview_lift`; sliders take `fluid()`, `track_inset()` and a `compact_thumb()`
matching the range slider's 24 × 18 handle; checkboxes take `label_size`,
`label_color`, `label_color_checked`, `label_gap` and `strike`.

## Interaction details

* **Button**: press, glow, pull, release. The button's layout box stays exactly
  the same during a pull; only the drawn path widens/compresses and translates.
  A pull of ~36 pt on a 114 × 40 button changes the painted width from 114 to
  ~133 logical pt while the hit box remains 114 × 40.
* **Switch**: the white knob grows into a clear lens on its own overflow canvas,
  so it leaves the 26 pt track instead of being clipped inside it; the track
  swells under the lens and release snaps on projected distance/velocity.
* **Slider / RangeSlider**: thumb lifts into a lens, track reads thicker, value
  is quantized to `step`, range thumb chosen by proximity.
* **Segmented / TabBar**: selection is a spring (1000/80); pressing a member
  moves the lens immediately, dragging follows the finger, and release settles
  from the last moved sample in point space with the pre-release velocity.
  A fast drag compresses the floating lens vertically (and widens it slightly);
  a slow drag leaves it round. The response is a smoothstepped function of the
  pointer's velocity, fed into a spring, so it eases in and bounces back.
  TabBar is deliberately a selection control, with no long-press menu.
* **Menu**: rows can be scrubbed; the highlight plate follows with spring
  smoothing and rubber resistance past the first/last row; release selects.
* **Sheet**: the whole overlay receives the drag; the panel follows with
  `rubber_beyond`, and distance > 120 pt or downward velocity > 900 pt/s
  dismisses it.

## Verification

* `cargo test --workspace` — 33 tests, all passing:
  * 15 physics tests in `rubber_physics`;
  * 6 gesture tests in `liquid_interaction`;
  * 5 theme tests;
  * 5 texture tests;
  * 2 renderer/path tests.
* `cargo run -p gpui_glass_demo --example visual` renders the full demo to
  `/tmp/gpui_glass_demo_dark.png` and `..._light.png` through the headless
  Metal renderer. This verifies the static layers without a window server.
* `cargo run -p gpui_glass_demo --example states` exercises menu-open,
  sheet-open, dialog-open, a real pointer pull on a button, and tab selection,
  writing `/tmp/glass_*.png`. It asserts the button's captured layout
  bounds before/after the pull (114 × 40 unchanged) while the painted extent
  grows.

### Known limits

* No backdrop sampling / real blur / displacement refraction (see above).
* Text entry is GPUI key-event based: typing, backspace, delete, arrows,
  home/end and submit work; full IME marked-text composition is not wired.
* The press light is a cached radial texture, not a true gaussian blur of the
  backdrop.
* The noise film is cached per size bucket; resizing a glass pane by a few
  points reuses the bucket and scales the texture rather than regenerating.
* Dock magnification scales/positions absolute icon layers; it does not reflow
  the page.

## Upstream

GLISSE by Kelvin Zhang / the Glisse Fast fork. The component names, API shape,
CSS tokens and interaction specification are theirs; this crate is an
independent GPUI rendering and physics port. MIT.
