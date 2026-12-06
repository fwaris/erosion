# Sample apps

| Sample | Android application ID | iOS scheme |
|---|---|---|
| [Controls Gallery](gallery/src/lib.rs) | `study.samples.gallery` | `Gallery` |
| [Falling Blocks](falling-blocks/src/lib.rs) | `study.samples.blocks` | `FallingBlocks` |
| [Field Catch](field-catch/README.md) | `com.erosion.fieldcatch` | `FieldCatch` |

Each sample’s `android/app/` and `ios/` directories contain its native projects. The shared Android build conventions and device probes live in [android/](android/), and the common XCTest source lives in [ios/](ios/). The native framework hosts live in [framework/android/](../framework/android/) and [framework/ios/](../framework/ios/).

## Two ways to use typed messages

In [Falling Blocks](falling-blocks/src/view.rs), the Left button declares `Msg::Move(Move::Left)`. A swipe on the board goes through `classify_swipe` and reaches the same `Game::apply_move` rule. The game keeps its board, score, and phase together. The app adapter handles clock ticks, navigation, and saving the high score. [Input and game rules](falling-blocks/src/lib.rs)

[Field Catch](field-catch/src/lib.rs) implements `ErosionApp` and feeds player intents and peer events through a reducer that returns effects. All three samples register their constructors with `erosion_app!(name, constructor)`. The macro supplies the `AppAdapter` that mounts bindings and delivers messages. Gallery binds form values next to each control and handles device completions in `on_host_event`.

## Run one sample

From any sample directory, run `./scripts/run-android.ps1` on Windows, `bash scripts/run-android.sh` on macOS, or `bash scripts/run-ios.sh` on a Mac. Use `-BuildOnly` (PowerShell) or `--build-only` (Bash) to produce a release APK without installing it. The APK is in `android/app/build/outputs/apk/release/`. Xcode products are in `build/ios/Build/Products/`. Each sample owns its platform projects and generated output. Cargo shares the repository’s `target/` cache across samples.

Run from the repository root after [installing the platform toolchain](../README.md#first-build-from-a-clone). Each command builds, installs, and opens the selected application. Each app links its own Rust crate to the shared native bridge. Android packages its JNI library in the selected app module, and iOS generates a separate Xcode project for each app. Only Field Catch resolves WebRTC.

| Sample | Android on Windows (PowerShell 7) | Android on macOS (Bash) | iOS on a Mac (Bash) |
|---|---|---|---|
| Controls Gallery | `./scripts/run-android.ps1 gallery` | `bash scripts/run-android.sh gallery` | `bash scripts/run-ios.sh gallery` |
| Falling Blocks | `./scripts/run-android.ps1 falling-blocks` | `bash scripts/run-android.sh falling-blocks` | `bash scripts/run-ios.sh falling-blocks` |
| Field Catch | `./scripts/run-android.ps1 field-catch` | `bash scripts/run-android.sh field-catch` | `bash scripts/run-ios.sh field-catch` |

**Android.** Start an emulator or connect a phone with USB or wireless debugging enabled. With multiple devices connected, use `adb devices -l` and append `-Serial <serial>` on Windows or `--serial <serial>` on macOS.

**iOS.** Start an iPhone simulator, or pass its UDID to boot it, for example `bash scripts/run-ios.sh gallery "$SIMULATOR_UDID"`. List simulators with `xcrun simctl list devices available`. For a paired physical iPhone, set `DEVELOPMENT_TEAM` to your Apple team ID and run `bash scripts/run-ios.sh gallery --device "$IPHONE_UDID"` with the phone unlocked. Find the device with `xcrun devicectl list devices`.

**Field Catch multiplayer.** Builds use Firebase when the build account has `~/.config/erosion/field-catch-firebase.json`. Otherwise, start `cargo run --locked -p field-catch-broker` in a separate terminal. Android forwards port 8787 automatically in local mode. An iOS simulator can use the broker on its Mac. For a physical iPhone or players on separate computers, follow the [Field Catch network setup](field-catch/README.md).

## Build and test all three

Run `cargo test --workspace --locked` for shared Rust logic. On Windows, use `./scripts/build-samples-android.ps1` for release APKs and `./scripts/test-samples-android.ps1 -Serial <serial>` for instrumentation. On a Mac, use `bash scripts/build-samples-android.sh` for all Android release APKs, `bash scripts/run-android.sh gallery --build-only` for one, and `bash scripts/build-ios.sh` for release simulator builds and `bash scripts/test-samples-ios.sh "$SIMULATOR_UDID"` for XCTest.

## Controls Gallery

The home screen has one accent control and a searchable catalog. The group headings organize links on the same screen. Back returns to the filtered list.

```mermaid
flowchart LR
    Home["Controls Gallery"] --- Controls["Controls & data"]
    Home --- LayoutGroup["Layout & motion"]
    Home --- Native["Media & device"]
    Controls --> Inputs["Inputs & form state"]
    Controls --> Monitor["Live monitor"]
    Controls --> StaticCharts["Static charts"]
    Controls --> Projects["Projects"]
    Projects --> Detail["Project detail"] --> Editor["Edit task"]
    Controls --> List["Keyed collections"]
    LayoutGroup --> Layout["Layout"]
    LayoutGroup --> Motion["Motion & navigation"]
    Motion --> Sheet["Preview sheet"]
    Sheet -->|Dismiss| Motion
    Native --> Video["Video surface"]
    Native --> Ink["Drawing surface"]
    Native --> Device["Device utilities"]
```

The [catalog](gallery/src/catalog.rs) defines search terms and destinations. The [layout exhibit](gallery/src/layout.rs) builds the panel diagrams. Each [device example](gallery/src/device.rs) pairs its controls with its own pending request and result.

Open [Projects](gallery/src/projects.rs), filter the list, and edit a task. Back discards an unfinished edit and returns to the same filtered list after leaving the detail page. Save keeps the task for this app session. Returning to the catalog closes the section and releases its filter.

[Live monitor](gallery/src/monitor.rs) receives simulated quotes from a Rust worker through a bounded channel. Leave the phone untouched to see the batch count advance. Pause freezes the prices, Resume continues from them, and Back releases the feed. [Channel and lifecycle guide](../website/docs/navigation.md#receive-messages-from-background-work).

**Static charts** covers line styles, bars and columns, scatter, area, histograms, pie and donut charts, candlesticks, error bars, box plots and a projected terrain surface. Read a value against its labeled grid or use the text readings beneath each plot. [Gallery example](gallery/src/static_charts.rs) · [Plotters adapter and styling](../charts/README.md)

### Responsive layout

The Gallery’s **Layout** exhibit uses labeled, colored panels to demonstrate rows, columns, wrapping, overlays and adaptive layout.
`widgets::flow(key, gap, children)` lays out intrinsic-width controls such as
buttons in declaration order and wraps a child when it would exceed the
container width. The gap applies between items and between lines, in logical
points or dp. Put the flow inside a scroll container for vertical scrolling.

For a change to the screen structure, handle `HostEvent::WindowResized { width }`
and store `WidthClass::from_width(width)` in the app model. The default class
is compact. A window of 600 logical units or wider is wide. The Gallery uses
a column for its panels on compact windows and a row on wide windows. A flow
responds to its own available width even when the window class stays the same.

## Add a screen to your own app

Start with the [standalone app generator](../website/docs/getting-started.md#create-a-standalone-app). It creates the Rust crate, platform projects, and launch scripts in your app’s repository.

For a second screen, follow [Controls Gallery](gallery/src/lib.rs). Give the destination a variant in your own `Page` enum. Bind the button to a message such as `Msg::Open(Page::Detail)`, then push the page in `update`. The view reads `nav.current()` to choose what to draw. When the user goes back, the previous page reads the current model, including any edits you kept there.

Gallery implements `ErosionApp` so it can receive system Back in `on_host_event` and return `nav.navigation()` to the host. `erosion_app!("gallery", Gallery::open)` passes the storage directory and saved snapshot to Gallery’s constructor. The [navigation guide](../website/docs/navigation.md) follows this path through a tap, a page change, and a late device reply.

## Assets

The clip, its poster, the Gallery artwork and the Gallery and Falling Blocks icons were generated for this repository with [the asset script](../scripts/make-sample-assets.py). They use original synthesized imagery and tones. To regenerate them, run the script with Python 3 and FFmpeg with H.264 and AAC encoding available. The Gallery packages the clip in its Android assets and iOS app bundle.
