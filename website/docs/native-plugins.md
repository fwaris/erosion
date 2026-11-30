# Native plugins

A native capability library adds an operation to a generated app. The app calls a Rust function and receives a result through its ordinary update loop. The library supplies the Java and Swift implementations. **Controls Gallery → Device utilities → Choose a contact** uses this path to display the name of one selected contact.

For an embedded view such as a carousel or WebView, use a control factory in the same plugin package. Erosion mounts the view, reconciles its keyed children, and disposes its callbacks when it leaves the tree. [Add a control to an app](plugin-controls.md)

## Use a library

In your app’s `Cargo.toml`, add the plugin under the existing dependencies table. Copy the Git URL and revision from your app’s `erosion-ui` entry for the two libraries shipped in the Erosion repository. List each plugin you want to compile under the app package’s metadata. Run `cargo check` to resolve the added dependency, then commit both `Cargo.toml` and `Cargo.lock`. Teammates can build with the usual locked scripts.

```toml
[dependencies]
erosion-contact-picker = { git = "https://github.com/fwaris/erosion", rev = "<same revision as erosion-ui>" }

[package.metadata.erosion]
plugins = ["erosion-contact-picker"]
```

On a button press, allocate a request ID, record the owner in your model and queue `erosion_contact_picker::pick_contact(id)` in your app’s effects. On `HostEvent::CapabilityResult { id, outcome }`, look up the pending request. Call `erosion_contact_picker::result(outcome)` to get a display name or a typed `PickError`. Return `Effect::CancelCapability { id }` if the owner leaves and no longer needs the result. Clear attachment-owned pending UI on detach. A new request may reuse an old local ID; Erosion retires its previous native ID.

Run the app’s usual Android or iOS script. In an older generated app, update the framework revision and include the generated sources in the native projects: Android’s app source set needs `../../build/android/jni/plugins` (relative to the app module) and the XcodeGen app target needs `generated/App-plugins`. The pinned native build helpers generate both directories. The Rust build helper reads Cargo metadata and generates the platform registry.

### What gets compiled

The Cargo dependency gives your Rust code access to the library. The metadata entry tells the mobile build to include its native implementation. Here is what happens when you run the generated app’s Android or iOS launcher:

1. The Rust build helper reads the locked Cargo dependency graph, finds your app’s plugin list, and looks up each direct dependency’s manifest.
2. It stages the declared platform sources under the plugin ID and writes a registry that associates each runtime ID with its native entry type. Gradle compiles the Java sources into the Android app. Xcode compiles the Swift sources into the iOS app target. The generator is only needed when you create an app.
3. When the app requests a capability, the host looks up that ID and invokes the registered handler. The response goes back to the Rust app instance that made the request.

A Java filename can appear in two libraries when the classes have distinct fully qualified names. Give Swift files distinct basenames and Swift types distinct names across the app target. The staging directories keep source files separate on disk, but both libraries compile into the same Swift module.

### Pick the lifetime of the work

| Where the input comes from | Example | What the app keeps |
| --- | --- | --- |
| A single native interaction | Choose one contact | A pending request ID and the feature that should receive the result |
| An OS observer | Watch battery status | A subscription handle that the owner can cancel |
| A Rust worker | Generate Live Monitor quotes | An app sender for the worker and a way to stop the worker |

The contact picker below uses the request-ID API. A library implementing `NativeOperation` can instead offer a typed one-shot through `Commands::perform`. For repeated readings, follow [Watch a native source](#watch-a-native-source).

## Write a library

Keep the Rust wrapper, Java sources, and Swift sources in the Cargo package. Declare them in the package manifest. The app lists the Cargo package name; the plugin ID identifies requests at runtime.

```toml
[package.metadata.erosion.plugin]
version = 1
id = "dev.example.notes"
android = { sources = "android", entry = "dev.example.notes.Notes" }
ios = { sources = "ios", entry = "NotesPlugin" }
```

* The Rust wrapper builds an `Operation::Plugin { library, method, payload }` and decodes `Outcome::Plugin { payload }` into a domain type. Validate the payload and map standard cancellation, denial, busy, unavailable, and failure outcomes for callers.
* Android’s entry class implements `NativePlugins.Handler` with a public no-argument constructor. It receives the activity, method, payload and a per-request call object. Use `call.launch` for an activity result, `call.succeed` for a JSON value and `call.end` for a terminal status. Use `call.requestPermissions` when a runtime grant is required; its callback receives the Android permissions and grant results. Register any extra teardown with `call.onCancel`.
* An iOS entry implements `NativePlugin` in the app target. It receives a presenting controller and a completion closure and returns a cleanup closure. Retain delegates until completion or cancellation. Return a dictionary such as `["status":"plugin", "payload":name]`. Both hosts run handlers on the UI thread; marshal background completions back to that thread.
* The host builds a registry per attachment. Erosion correlates one terminal result with its request even when the route changes. Cancellation or host replacement retires that request. The app decides which model or visit still owns the result.
* The helper reads the locked dependency graph and includes sources for explicitly enabled direct library dependencies. Put each platform's sources inside the package. Give Swift entry types and filenames distinct names across libraries since they compile into the app module. This first version packages source files. If a library needs another SDK, resources, signing entitlements, or a privacy description, document the native project changes for its consumer.

The contact picker uses Android’s contact-selection intent and iOS’s system contact picker. Its output is one display name; it requests no address-book-wide permission. An operation that needs broader access must handle the platform authorization flow, and the app owns its permission declarations and purpose text. [Contact picker implementation](https://github.com/fwaris/erosion/tree/main/plugins/contact-picker)

## Watch a native source

In Gallery, open **Device utilities → Battery monitor → Start**. Connect a charger while the exhibit is open to see the charging state change. **Stop** retires just that watch. The Gallery also cancels when you leave the exhibit. An app-wide indicator can keep its handle in a longer-lived model and continue across navigation. [Battery monitor source](https://github.com/fwaris/erosion/tree/main/plugins/battery-monitor)

Use a subscription when an operating system or native SDK supplies several replies to one request. The battery library publishes an initial reading and listens for changes until its owner stops it. Add `erosion-battery-monitor` as a direct Cargo dependency at the same revision as Erosion and include its name in `package.metadata.erosion.plugins`. Both native registrations come from the crate. The built-in `WatchLocation` uses the same Rust interface and the app’s existing location declarations.

Store a `Commands<Msg>` in the app and return `Some(&mut self.commands)` from `ErosionApp::commands`. In the update handler, the feature can then own one watch:

```rust
Msg::Start if self.watch.is_none() => {
    self.watch = Some(self.commands.subscribe(WatchBattery, Msg::Battery));
}
Msg::Stop => {
    if let Some(handle) = self.watch.take() {
        self.commands.cancel(handle);
    }
}
```

Declare `Msg::Battery(StreamEvent<BatteryReading, String>)`. A `Next(reading)` carries the current percentage and charging state. Both can be unknown. On `Finished` or `Failed(error)`, clear the handle. Permission denial comes through the source’s error type. Erosion reports an unavailable provider, a malformed payload, or overflow as distinct framework errors. For a single result, `commands.perform(ReadClipboard, Msg::Pasted)` stores a completion that can run once.

Each call has its own handle, even when two screens observe the same sensor. A route change keeps the watch alive. Gallery explicitly cancels its battery watch on Back. An app-wide indicator can retain its handle across navigation. Cancellation discards queued readings without sending another message. Detach retires all handles. Clear the model’s handles in `on_detach` and store any intent to restart separately from the attachment. The operating system determines when a background provider can run.

### Implement a provider

Implement `NativeSubscription` in the plugin crate. Set `Item`, `Error`, the delivery policy, and the native source descriptor. The default decoders deserialize JSON into the two domain types. Override `decode_item` or `decode_error` when the SDK uses a different representation or values need validation. The package metadata uses the same registration as a one-shot plugin.

On Android implement `NativeStreams.Provider.subscribe`. On iOS implement `NativeSubscriptionPlugin.subscribe`. Register the OS callback, pass JSON-compatible values to the per-invocation sink with `emit`, and return a cleanup action that unregisters the listener. A provider may emit its first reading before returning. Use `finish()` for normal completion or `fail(error)` for a source failure. The sink accepts calls from SDK threads. Providers that share an OS observer must keep it running until the last subscriber leaves.

Choose `Policy::Latest` for state such as charge level. A newer pending reading replaces the previous one. Choose `Policy::Ordered` for distinct events. Each invocation buffers 128 pending items. If that buffer fills and another item arrives, the host stops the provider, delivers the 128 accepted items, then sends `Failed(Overflow)`. A separate terminal slot preserves completion under load. Each ready source delivers up to eight frames per main-loop turn so another observer or a UI action can run.

For work your app starts in Rust, such as the Gallery quote simulator, give the worker an `AppSender<Msg>`. Use native subscriptions when the host must register and release an operating-system or SDK observer. [Background worker walkthrough](navigation.md#receive-messages-from-background-work)
