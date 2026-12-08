# Install

Pick the binding that matches where the numbers are needed. All of them run the same engine
through the same JSON contract.

=== "Python"

    ```bash
    pip install fbc_core
    ```

    One abi3 wheel per platform, so a single wheel serves every supported interpreter from
    3.12 onwards. Wheels are published for linux (x86_64 and aarch64), macOS (x86_64 and
    arm64) and Windows (x86_64).

=== "JavaScript"

    ```bash
    npm install fbc-core
    ```

    The package carries the wasm module and a wrapper over it: no bundler, no generated glue,
    and nothing to configure. It works in a browser and in Node.

=== "Command line"

    ```bash
    cargo install --git https://github.com/matthiaskoenig/fbc-core fbc-core-cli
    ```

=== "Rust"

    ```toml
    [dependencies]
    fbc-core-frog = { git = "https://github.com/matthiaskoenig/fbc-core" }
    fbc-core-model = { git = "https://github.com/matthiaskoenig/fbc-core" }
    sbmlsim-sbml = "0.73"
    ```

    The library crates are not on crates.io yet, so a project depends on them from the
    repository. See [Rust](rust.md) for a whole FROG analysis with them.

## Python version support

The floor is **3.12**, and one `cp312-abi3` wheel serves 3.12 through 3.15 and every later
interpreter. There is no upper bound: a new interpreter is served by the wheel that already
exists, rather than waiting for a release.

## Building from source

A source build needs a Rust toolchain. The browser module additionally needs the
`wasm32-unknown-unknown` target:

```bash
rustup target add wasm32-unknown-unknown
cargo build -p fbc-core-wasm --release --target wasm32-unknown-unknown
node js/build.mjs
```

`js/build.mjs` copies the module into the npm package and into `docs/demo/`, which is how the
[live demo](in-the-browser.md) gets the module it loads.
