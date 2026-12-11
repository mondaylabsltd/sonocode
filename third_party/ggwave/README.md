# ggwave (vendored)

The physical layer of SonoCode: [ggwave](https://github.com/ggerganov/ggwave) by Georgi Gerganov, MIT licence (`LICENSE`; the Reed–Solomon code in `src/reed-solomon` carries its own `LICENSE`).

- `include/`, `src/`: the C++ library at commit `060aec7` (2026-04-16), unchanged. The Rust crate (`src/rust`) compiles it with `cc`.
- `src/core/vendor/ggwave.js`: the official WebAssembly build, npm package `ggwave` 0.4.0, unchanged except for two lines: it exports the factory as an ES module, and does not treat Node specially (`ENVIRONMENT_IS_NODE = false`; the module is embedded, nothing is read from disk). It produces and decodes the same waveforms (`test/test-rust.js` checks both directions).
