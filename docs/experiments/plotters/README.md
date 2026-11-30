# Plotters in Live Monitor

Open **Controls Gallery → Live monitor**. ALDR, BRCH and CEDR still update once per second. Tap the ALDR line or use **Previous** and **Next** to inspect a quote. Pause the feed to hold the whole window still. A selected quote stays selected after resuming, until 60 newer quotes have replaced it. Leaving Monitor drops the window.

## Direct Plotters adapter

The optional chart crate now accepts ordinary Plotters drawing code. Gallery supplies the styling, accessible readings and sample selection. All 14 static examples use the public drawing-area API. The area example combines a translucent fill, dashed comparison line, legend and rotated label. The 3D terrain includes an RGB bitmap color scale. Both examples were inspected on a Samsung Galaxy S24 and an iPhone 18 Pro simulator. [Adapter and migration guide](../../../charts/README.md)

| Release measurement | Previous chart wrappers | Direct Plotters adapter |
| --- | ---: | ---: |
| Android Gallery APK, arm64 and x86-64 | 13,566,885 bytes | 14,562,853 bytes |
| Gallery executable, arm64 iOS simulator | 2,299,600 bytes | 2,634,288 bytes |
| Mean Rust render per batch | 12.00 µs | 15.37 µs |
| Mean update through serialization | 61.35 µs | 72.80 µs |
| Mean serialized reply | 6,677.9 bytes | 7,782.3 bytes |

The baseline here includes the 14 chart examples and gridded live chart that existed immediately before the adapter migration. Timings are medians of seven alternating runs of both release test executables on the same Windows machine. Each run measured 1,000 updates after filling the 60-quote history. Both versions sent full screen replies. The package comparison includes the entire Gallery, bitmap encoding, and styling changes.

## Original line-chart experiment

The screenshots and measurements below describe the initial optional line chart.

| Samsung Galaxy S24 | iPhone 18 Pro simulator, dark appearance |
| --- | --- |
| ![Samsung showing a selected ALDR quote](android.png) | ![iPhone showing the ALDR line and the selected price and time](iphone.png) |

## What did it cost?

Both variants use the same scrollable Monitor and release settings. The chart-free Gallery disables its default Cargo feature. The Android APK contains arm64 and x86-64. The iPhone comparison measures the arm64 simulator executable inside Gallery.app.

| Measurement | Chart-free | Chart enabled |
| --- | ---: | ---: |
| Android release APK | 13,186,485 bytes | 13,378,501 bytes (+187.5 KiB) |
| iOS release executable | 2,125,200 bytes | 2,191,536 bytes (+64.8 KiB) |
| Rust render, mean | 2.98 µs | 10.70 µs |
| Rust update through serialized reply, mean | 13.26 µs | 46.99 µs |
| Serialized reply per quote batch, mean | 2,245 bytes | 5,110 bytes |
| Samsung frame duration, median / 95th percentile | 9 / 16 ms | 14 / 22 ms |
| Frames missing their deadline | 20 of 40 | 20 of 40 |

The Rust timings are the median of five run means, using the release profile on the Windows development machine. The harness filled the history, then drove 1,000 deterministic updates through the Erosion engine. Render time includes building the screen and mounting its bindings. The longer timing includes the update, screen comparison and JSON encoding. Run the same comparison with these commands.

```sh
cargo test --locked --release -p sample-gallery measure_full_window -- --ignored --nocapture
cargo test --locked --release -p sample-gallery --no-default-features measure_full_window -- --ignored --nocapture
```

The Samsung measurement used the same phone, orientation and release APK settings, with three seconds of warm-up followed by 20 seconds of live quotes per variant. Android’s `dumpsys gfxinfo` counted frames drawn during that interval. These short runs measure the whole Gallery, including text updates and layout. They do not isolate the cost of native stroke drawing.

## What the backend buys us

The app adds one Cargo dependency. Plotters projects the prices into logical canvas coordinates and emits one polyline for up to 60 prices. A second shape marks the selected price. The same projected coordinates determine which sample a tap selects. Samples occupy equal horizontal intervals in arrival order. The UTC labels show the actual times of the endpoint and selected samples, including across pauses.

The app owns the feed, selection and visit lifetime. Android and iOS use their existing canvas, text and button controls. Falling Blocks, Field Catch and a freshly generated, unedited starter each resolved without Plotters for both mobile targets. [Chart implementation](../../../charts/src/lib.rs) · [Gallery history and controls](../../../samples/gallery/src/monitor/history.rs)

## What to change before expanding

Keep the vector backend for low-frequency lines. The first place to investigate for faster feeds is screen transport. Every measured tick sent a full screen in both variants. Erosion’s current comparison descends through rows, columns and overlays. A change inside Monitor’s scroll container falls back to sending the screen. Extending the generic scroll comparison and checking the native patch paths would let us measure the cost of updating just labels and shapes. Repeat the frame measurements before adding chart types or increasing the feed rate. [Screen comparison](../../../framework/src/changes.rs)

## Verification

- The workspace tests passed. The chart tests cover empty, single-point, flat and changing series, canvas-edge hits and outside touches. Gallery tests cover expired selections and replies from prior runs.
- Gallery, Falling Blocks and Field Catch built in release mode for Android and iOS Simulator. The Samsung Gallery interaction suite passed. Plot taps, stepping, stable selection, pause/resume and reopening were exercised on Samsung hardware and an iPhone simulator.
- On the Galaxy S24 the chart and its controls fit at 360 logical units wide, including with the system font scale set to 1.45. The iPhone UI test exercised dark appearance on the 18 Pro and accessibility-medium text on both the 18 Pro and the narrower 17e.
- Android’s accessibility tree and iOS XCTest exposed the chart description, step controls, and selected price and time. Spoken output and continuous focus under VoiceOver and TalkBack still need a listening test.
