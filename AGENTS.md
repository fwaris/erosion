# Building native apps with Erosion

Find the nearest existing feature and follow its state, message, view, and test conventions. This file covers the framework checkout. A standalone app uses its own repository, its pinned Erosion revision, and its local launch scripts. If you change what the generator produces, check the instructions that ship with the app. [Generator and app setup](website/docs/getting-started.md) · [Generated AGENTS.md template](cargo-erosion/template/AGENTS.md) · [Sample build guide](samples/README.md)

The app owns its model, messages, navigation decisions, and persistence. `erosion-ui` defines the Rust view and runtime APIs. The native host connects the engine to Android Views and UIKit. Optional crates add charts and native plugins. For Field Catch networking, credentials, and paired-device tests, read its [local instructions](samples/field-catch/AGENTS.md).

## Prefer a functional-reactive update loop

Follow this flow for an interactive feature:

    native event → typed message → update(model, input) → new model + effects
                                                           │         │
                                                           │         └─ execute → result input
                                                           └─ view(model) → native controls

- **Model** owns the facts needed to describe the screen. Use enums with associated data for mutually exclusive states. For example, put the request ID inside a `Saving` variant so only an active save can receive that completion.
- **Messages** describe user intent or something that happened. A button and a keyboard submit can both produce `Msg::Save`. Match on variants and their typed payloads in one place. Validate the action against current state even if the control was enabled at render time.
- **Update** should be a pure function wherever practical. Given the same state and input, it should produce the same next state and requested effects. Pass timestamps, seeds, and external results as data. Local mutation of an owned model is fine. Return an effect describing a save, permission request, or network send, then feed its completion through the same update path. Match asynchronous replies to their pending request in the model.
- **View** is a projection of the model. Write controls in display order using `view!`, ordinary component functions, conditionals, and loops. Use typed control builders. Keep icons on buttons, glyphs on pins, and geographic overlays on maps. Put intent next to its source, for example `.on_press(Msg::Save)`. Give each interactive control a stable key and derive repeated keys from item IDs so focus, native identity, and message bindings survive a reorder.
- **Application adapter** implements the framework's `Application` interface. The app reads clocks, restores saved values, and decides which effects to request. The framework decodes native events and delivers the effects to the host. Register an `ErosionApp` with `erosion_app!(name, constructor)`. The macro wraps it in `AppAdapter`, which owns the mounted bindings. Direct `Application` implementations can use `MountedView<Msg>`. Route timers, lifecycle changes, and device callbacks into the update loop as inputs.

The generated starter uses the same named registration as the samples. A single screen can also use `erosion_app!(Model::default, update, view);`. For a richer app, `ErosionApp::update(&mut self, msg)` can call a pure domain reducer and queue its effects. The adapter dispatches a bound press to the app once, maps typed command replies to messages, and forwards unbound host inputs such as Back or a clock tick to `on_host_event`. [Starter source](cargo-erosion/template/src/lib.rs) · [Adapter and dispatch](framework/src/app.rs)

## Model navigation and screen lifetimes in Rust

Screens in a running sample share one Rust application instance. Pass each view the state it needs. For example, Field Catch’s map and AR views read the same match, so switching views preserves the flight and score.

- For a page stack, keep `Routes<Page>` in the app model. Handle navigation intent in update: push a page, present a modal, or pop on Back. Render `nav.current()` and return `nav.navigation()` from the app’s `navigation()` hook. Erosion tracks the native visit identity. [Navigation guide](website/docs/navigation.md)
- Give state an explicit lifetime. Keep shared domain data in the app model. Put a visit-local draft in its page variant. Popping that entry drops the draft. A feature can bind its own messages and lift them with `ViewScreen::map_msg`. See the [Projects exhibit](samples/gallery/src/projects.rs). If a save continues after navigation, apply its result by request and item ID. Let the native editor manage cursor selection and keyboard composition. Persist values that must survive process exit.
- Let each host apply the transition. UIKit uses a navigation controller and reports a completed swipe-back to Rust. Android changes the view hierarchy within the activity and sends system Back to Rust. Test that a completed Back pops exactly once and a cancelled iOS swipe keeps the current route. [UIKit host](framework/ios/Host/ErosionApp.swift) · [Android host](framework/android/src/dev/erosion/host/ErosionActivity.java)

## Choose how input reaches the model

| Producer | API and ownership |
| --- | --- |
| An app-owned Rust worker | Clone the `AppSender<Msg>` supplied to `on_attach`. Call `try_send` from the worker. Decide what to do with the message returned by `Full` and stop on `Closed`. Live Monitor stops its worker on pause or exit and tags batches by run so a delayed batch cannot update a restarted feed. [Monitor](samples/gallery/src/monitor.rs) |
| One native result | For a `NativeOperation`, call `commands.perform(operation, map_reply)`. Store `Commands<Msg>` on the app and expose it through `ErosionApp::commands`. Existing effects using request IDs still work. The contact picker uses this path and matches the result to its pending request. [Typed commands](framework/src/commands.rs) · [Gallery device examples](samples/gallery/src/device.rs) |
| An OS or native SDK observer | Call `commands.subscribe(source, map_event)`. Keep the handle with its owner and cancel when that owner is done. Use latest-value delivery for readings and ordered delivery for distinct events. Handle completion, failure, and ordered-buffer overflow. Navigation can leave a watch active. Detach retires handles. Persist the intent to restart separately. [Battery monitor](plugins/battery-monitor) · [Native subscriptions](website/docs/native-plugins.md) |

## Extend the framework from an app

- Compose existing controls in Rust first. A new domain message, section, or reusable group of buttons belongs in the app. For a chart, use the optional `erosion-charts` adapter and Plotters builders. Keep the data, styling, accessible readout, and selection in the app. [Charts guide](website/docs/charts.md)
- A native plugin can supply operations, subscriptions, mounted controls, or a combination. The consumer adds a direct Cargo dependency and lists its package name in `package.metadata.erosion.plugins`. The build helper uses locked Cargo metadata to stage Java and Swift sources and generate registration. Add a provider through this path without extending a core enum or editing the host dispatch switch. The consuming app owns permission declarations, purpose strings, and signing settings. [Gallery manifest](samples/gallery/Cargo.toml) · [Plugin packaging](website/docs/native-plugins.md)
- For a native control, declare its props, events, version, and child policy in the plugin contract. Use the generated Rust, Java, and Swift types. Keep the native instance alive across updates to the same keyed control. Release observers on disposal and ignore callbacks from retired mounts. In a container, the plugin lays out native slots and Erosion reconciles the keyed child controls. Gallery’s carousel contains a working Rust-bound button. Its WebView keeps its scroll position when a sibling counter changes. [Control authoring guide](website/docs/plugin-controls.md) · [Gallery exhibit](samples/gallery/src/plugin_controls.rs)
- Use logical units for layout (Android dp and iOS points). `.margin((16, 8))` sets space outside a control, `.padding((16, 8))` sets space inside, and `.spacing(8)` sets the sibling gap. The pair is horizontal then vertical. Four values are top, end, bottom, start. Start and end follow the reading direction. Use `SurfaceColor` for light and dark fills and borders. For a WebView, Erosion positions the native viewport and HTML styles its document. [Layout example](samples/gallery/src/layout.rs) · [Styling guide](website/docs/styling.md)

## Choose the scale that fits the feature

- **Falling Blocks** shows the small version. Buttons and swipes converge on typed moves. The game applies those moves to its owned board, and a seeded generator makes piece order repeatable. Start here for a local, synchronous screen. [Game and adapter](samples/falling-blocks/src/lib.rs) · [Declarative view](samples/falling-blocks/src/view.rs)
- **Field Catch** shows the effectful version. Its app-level `update(model, event, now, wall_ms)` returns a model and effects. Inside it, `step_match(state, event, now)` owns turn transitions and scoring. The scene projection derives map and AR data from the same match. Use this structure when local actions compete with peer messages, timers, or device callbacks. [App update](samples/field-catch/src/lib.rs) · [Match rules](samples/field-catch/src/game.rs) · [Scene](samples/field-catch/src/scene.rs) · [Two-peer replay](samples/field-catch/src/replay_tests.rs)

Keep the pattern local to the app. Introduce a shared framework abstraction when multiple apps need the same behavior and the existing API makes it hard to express.

## Implement and verify a cross-platform change

1. Find the nearest sample, add the state and messages, and exercise the transition in a Rust test. For asynchronous features, include the order that could break the feature, such as leaving and reopening a screen before the first save completes.
2. Run `cargo test --workspace --locked`. For changes to generated apps, create a standalone app outside the checkout and exercise its own launch scripts. For plugin changes, verify the native registration on both platforms and test cancel, detach, or removal while a callback is pending.
3. For shared renderer or bridge changes, build all three samples. On Windows use `./scripts/build-samples-android.ps1`. On macOS use `bash scripts/build-samples-android.sh` and `bash scripts/build-ios.sh`. Run the interaction suites with `./scripts/test-samples-android.ps1 -Serial <serial>` and `bash scripts/test-samples-ios.sh "$SIMULATOR_UDID"`. [Build and launch one sample](samples/README.md#run-one-sample)
4. Exercise the interaction that changed. For keyed controls, check focus, child actions, reordering, and state across a sibling update. For directional styling, check actual bounds, RTL, and both appearances. For a Field Catch AR reentry report, use the physical Android camera probe and repeat **View in AR → Back to map → View in AR** in a paired field with the reported recording conditions. Record which checks used simulated input, a simulator, or real devices. [Field Catch AR checks](samples/field-catch/README.md)
