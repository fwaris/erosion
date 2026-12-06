<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="website/docs/assets/brand/erosion-logo-dark.svg">
    <img src="website/docs/assets/brand/erosion-logo-light.svg" width="294" height="84" alt="Erosion">
  </picture>
</h1>

Build native iOS and Android apps in Rust. Erosion renders your screens with UIKit on iOS and Android Views on Android. [See this demo video for a variety of native mobile features used via Erosion](https://www.youtube.com/shorts/UTgffNSvUn4)

[![Field Catch on iPhone shows a kick aimed across the map. On Android, Falling Blocks shows a game in progress, and Controls Gallery shows a live price chart, 3D terrain, a video player, and a carousel.](website/docs/assets/sample-montage.webp)](https://fwaris.github.io/erosion-site/samples.html)

**Erosion 0.2.0** adds named app registration and moves Field Catch’s AR renderer into a typed app-local plugin. See the [release notes and migration guide](https://fwaris.github.io/erosion-site/release-0.2.0.html).

## Example: Build a counter

| iOS | Android |
| --- | --- |
| <img src="website/docs/assets/counter-ios.webp" width="320" alt="iPhone counter at zero with Increment and Decrement side by side"> | <img src="website/docs/assets/counter-android.webp" width="320" alt="Android counter at zero with Increment and Decrement side by side"> |

### 1. Create the app

With the [platform toolchains installed](https://fwaris.github.io/erosion-site/getting-started.html), install the generator and create a standalone repository:

```sh
cargo install --git https://github.com/fwaris/erosion.git --tag v0.2.0 --locked cargo-erosion
cargo erosion new counter --id com.example.counter --name Counter
cd counter
```

### 2. Put two buttons on the screen

The starter has one button. In `src/lib.rs`, replace everything above `#[cfg(test)]` with the code below. Each button sends a message to `update`, and `view` displays the new count. The `row` places the buttons side by side. Note: This style of [functional-reactive UI programming](https://en.wikipedia.org/wiki/Functional_reactive_programming) is heavily influenced by the [F# Elmish framework](https://elmish.github.io/elmish/) and by [Fabulous](https://github.com/fabulous-dev/Fabulous).

```rust
use erosion_ui::{
    app::ErosionApp,
    declarative::{button, row, screen, scroll, text, ViewScreen},
    design::Role,
    erosion_app, view,
};

#[derive(Default)]
struct Model {
    count: i32,
}

#[derive(Clone)]
enum Msg {
    Increment,
    Decrement,
}

fn update(model: &Model, msg: Msg) -> Model {
    let count = match msg {
        Msg::Increment => model.count.saturating_add(1),
        Msg::Decrement => model.count.saturating_sub(1),
    };
    Model { count }
}

impl ErosionApp for Model {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        *self = update(self, msg);
    }

    fn view(&self) -> ViewScreen<Msg> {
        view! {
            screen("Counter") {
                scroll("content") {
                    text("count", format!("Count: {}", self.count), Role::Title);
                    row("actions") {
                        button("increment", "Increment").on_press(Msg::Increment);
                        button("decrement", "Decrement").on_press(Msg::Decrement);
                    }
                }
            }
        }
    }
}

erosion_app!("app-counter", |_directory, _snapshot| Model::default());
```

The constructor receives the storage directory and optional saved snapshot. Add lifecycle, command, or navigation hooks to the same `ErosionApp` implementation as the app grows.

### 3. Run it

From the `counter` directory, run `cargo test --locked`, then launch the app:

| Target | Command |
| --- | --- |
| Android phone or emulator from Windows PowerShell | `./scripts/run-android.ps1` |
| Android phone or emulator from macOS | `bash scripts/run-android.sh` |
| Booted iPhone simulator from macOS | `bash scripts/run-ios.sh` |

For device selection, iPhone signing, and the rest of the framework, see the [Erosion documentation](https://fwaris.github.io/erosion-site/).

