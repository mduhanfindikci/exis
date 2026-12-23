# Third-Party Open-Source Licenses

EXIS itself is licensed under the [MIT License](LICENSE). EXIS compiles and links the open-source Rust crates listed below for Apple Silicon (`aarch64-apple-darwin`). All dependency licenses are automatically verified in CI via `cargo-deny check advisories bans licenses sources`.

## Mozilla Public License 2.0 (MPL-2.0) Notice

The following transitive dependencies are licensed under **MPL-2.0**. Pursuant to MPL-2.0 Section 3.2, the unmodified source code for these crates is publicly available from crates.io and their upstream repositories below. No modifications have been made to any MPL-2.0 source files.

| Crate | Version | License | Upstream Source |
| :--- | :--- | :--- | :--- |
| `cssparser` | `0.38.0` | `MPL-2.0` | https://github.com/servo/rust-cssparser |
| `cssparser-macros` | `0.7.1` | `MPL-2.0` | https://github.com/servo/rust-cssparser |
| `dtoa-short` | `0.3.5` | `MPL-2.0` | https://github.com/upsuper/dtoa-short |
| `option-ext` | `0.2.0` | `MPL-2.0` | https://github.com/soc/option-ext.git |
| `selectors` | `0.41.0` | `MPL-2.0` | https://github.com/servo/stylo |

## Full Dependency Inventory (`aarch64-apple-darwin`, 227 crates)

| Crate | Version | License | Source |
| :--- | :--- | :--- | :--- |
| `adler2` | `2.0.1` | `0BSD OR MIT OR Apache-2.0` | https://github.com/oyvindln/adler2 |
| `aho-corasick` | `1.1.5` | `Unlicense OR MIT` | https://github.com/BurntSushi/aho-corasick |
| `alloc-no-stdlib` | `3.0.0` | `BSD-3-Clause` | https://github.com/dropbox/rust-alloc-no-stdlib |
| `alloc-stdlib` | `0.3.0` | `BSD-3-Clause` | https://github.com/dropbox/rust-alloc-no-stdlib |
| `anyhow` | `1.0.105` | `MIT OR Apache-2.0` | https://github.com/dtolnay/anyhow |
| `base64` | `0.21.7` | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `base64` | `0.23.1` | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `bit-set` | `0.11.1` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-vec |
| `bit-vec` | `0.10.2` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-vec |
| `bitflags` | `2.13.2` | `MIT OR Apache-2.0` | https://github.com/bitflags/bitflags |
| `block-buffer` | `0.12.2` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| `block2` | `0.6.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `brotli` | `9.1.6` | `BSD-3-Clause AND MIT` | https://github.com/dropbox/rust-brotli |
| `brotli-decompressor` | `6.4.2` | `BSD-3-Clause/MIT` | https://github.com/dropbox/rust-brotli-decompressor |
| `byteorder` | `1.5.1` | `Unlicense OR MIT` | https://github.com/BurntSushi/byteorder |
| `bytes` | `1.12.2` | `MIT` | https://github.com/tokio-rs/bytes |
| `camino` | `1.2.6` | `MIT OR Apache-2.0` | https://github.com/camino-rs/camino |
| `cargo-platform` | `0.3.3` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cargo |
| `cargo_metadata` | `0.23.1` | `MIT` | https://github.com/oli-obk/cargo_metadata |
| `cargo_toml` | `1.0.1` | `Apache-2.0 OR MIT` | https://gitlab.com/lib.rs/cargo_toml |
| `cc` | `1.15.0` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `cfb` | `0.14.0` | `MIT` | https://github.com/mdsteele/rust-cfb |
| `cfg-if` | `1.0.5` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if |
| `const-oid` | `0.10.3` | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats |
| `cookie` | `0.18.4` | `MIT OR Apache-2.0` | https://github.com/SergioBenitez/cookie-rs |
| `core-foundation` | `0.10.1` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-foundation-sys` | `0.8.7` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics` | `0.25.0` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics-types` | `0.2.0` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `cpufeatures` | `0.3.2` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| `crc32fast` | `1.5.6` | `MIT OR Apache-2.0` | https://github.com/srijs/rust-crc32fast |
| `crossbeam-channel` | `0.5.17` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-utils` | `0.8.23` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `crypto-common` | `0.2.2` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| `cssparser` | `0.38.0` | `MPL-2.0` | https://github.com/servo/rust-cssparser |
| `cssparser-macros` | `0.7.1` | `MPL-2.0` | https://github.com/servo/rust-cssparser |
| `ctor` | `1.0.15` | `Apache-2.0 OR MIT` | https://github.com/mmastrac/linktime |
| `darling` | `0.24.1` | `MIT` | https://github.com/TedDriggs/darling |
| `darling_core` | `0.24.1` | `MIT` | https://github.com/TedDriggs/darling |
| `darling_macro` | `0.24.1` | `MIT` | https://github.com/TedDriggs/darling |
| `deranged` | `0.5.9` | `MIT OR Apache-2.0` | https://github.com/jhpratt/deranged |
| `derive_more` | `2.1.1` | `MIT` | https://github.com/JelteF/derive_more |
| `derive_more-impl` | `2.1.1` | `MIT` | https://github.com/JelteF/derive_more |
| `digest` | `0.11.3` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| `dirs` | `7.0.0` | `MIT OR Apache-2.0` | https://codeberg.org/dirs/dirs-rs |
| `dirs-sys` | `0.5.0` | `MIT OR Apache-2.0` | https://github.com/dirs-dev/dirs-sys-rs |
| `dispatch2` | `0.3.1` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `displaydoc` | `0.2.7` | `MIT OR Apache-2.0` | https://github.com/yaahc/displaydoc |
| `dom_query` | `0.30.0` | `MIT` | https://github.com/niklak/dom_query |
| `dpi` | `0.1.2` | `Apache-2.0 AND MIT` | https://github.com/rust-windowing/winit |
| `dtoa` | `1.0.11` | `MIT OR Apache-2.0` | https://github.com/dtolnay/dtoa |
| `dtoa-short` | `0.3.5` | `MPL-2.0` | https://github.com/upsuper/dtoa-short |
| `dunce` | `1.0.5` | `CC0-1.0 OR MIT-0 OR Apache-2.0` | https://gitlab.com/kornelski/dunce |
| `dyn-clone` | `1.0.20` | `MIT OR Apache-2.0` | https://github.com/dtolnay/dyn-clone |
| `embed-resource` | `3.0.12` | `MIT` | https://github.com/nabijaczleweli/rust-embed-resource |
| `embed_plist` | `1.2.2` | `MIT OR Apache-2.0` | https://github.com/nvzqz/embed-plist-rs |
| `equivalent` | `1.0.3` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/equivalent |
| `erased-serde` | `0.4.12` | `MIT OR Apache-2.0` | https://github.com/dtolnay/erased-serde |
| `fastrand` | `2.5.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/fastrand |
| `fdeflate` | `0.3.7` | `MIT OR Apache-2.0` | https://github.com/image-rs/fdeflate |
| `find-msvc-tools` | `0.1.18` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `flate2` | `1.1.11` | `MIT OR Apache-2.0` | https://github.com/rust-lang/flate2-rs |
| `fnv` | `1.0.7` | `Apache-2.0 / MIT` | https://github.com/servo/rust-fnv |
| `foldhash` | `0.2.0` | `Zlib` | https://github.com/orlp/foldhash |
| `foreign-types` | `0.5.0` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-macros` | `0.2.4` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-shared` | `0.3.1` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `form_urlencoded` | `1.2.3` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `getrandom` | `0.3.4` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `getrandom` | `0.4.4` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `glob` | `0.3.4` | `MIT OR Apache-2.0` | https://github.com/rust-lang/glob |
| `hashbrown` | `0.17.2` | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| `heck` | `0.5.0` | `MIT OR Apache-2.0` | https://github.com/withoutboats/heck |
| `html5ever` | `0.40.1` | `MIT OR Apache-2.0` | https://github.com/servo/html5ever |
| `http` | `1.6.0` | `MIT OR Apache-2.0` | https://github.com/hyperium/http |
| `httparse` | `1.10.1` | `MIT OR Apache-2.0` | https://github.com/seanmonstar/httparse |
| `hybrid-array` | `0.4.16` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/hybrid-array |
| `ico` | `0.6.0` | `MIT` | https://github.com/mdsteele/rust-ico |
| `icu_collections` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_locale_core` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer_data` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties_data` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_provider` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `ident_case` | `1.0.1` | `MIT/Apache-2.0` | https://github.com/TedDriggs/ident_case |
| `idna` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `idna_adapter` | `1.2.2` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/idna_adapter |
| `indexmap` | `2.15.0` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/indexmap |
| `infer` | `0.22.0` | `MIT` | https://github.com/bojand/infer |
| `itoa` | `1.0.19` | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa |
| `json-patch` | `5.0.0` | `MIT/Apache-2.0` | https://github.com/idubrov/json-patch |
| `jsonptr` | `0.8.2` | `MIT OR Apache-2.0` | https://github.com/chanced/jsonptr |
| `keyboard-types` | `0.8.3` | `MIT OR Apache-2.0` | https://github.com/rust-windowing/keyboard-types |
| `libc` | `0.2.191` | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc |
| `litemap` | `0.8.3` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `lock_api` | `0.4.14` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `log` | `0.4.35` | `MIT OR Apache-2.0` | https://github.com/rust-lang/log |
| `markup5ever` | `0.40.0` | `MIT OR Apache-2.0` | https://github.com/servo/html5ever |
| `memchr` | `2.8.4` | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr |
| `mime` | `0.3.18` | `MIT OR Apache-2.0` | https://github.com/hyperium/mime |
| `miniz_oxide` | `0.8.9` | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `miniz_oxide` | `0.9.1` | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `mio` | `1.2.6` | `MIT` | https://github.com/tokio-rs/mio |
| `muda` | `0.22.3` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/muda |
| `new_debug_unreachable` | `1.0.6` | `MIT` | https://github.com/mbrubeck/rust-debug-unreachable |
| `num-conv` | `0.2.2` | `MIT OR Apache-2.0` | https://github.com/jhpratt/num-conv |
| `objc2` | `0.6.5` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-foundation` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-graphics` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-encode` | `4.1.0` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-exception-helper` | `0.1.1` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | `0.3.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-io-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-io-surface` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-web-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `option-ext` | `0.2.0` | `MPL-2.0` | https://github.com/soc/option-ext.git |
| `parking_lot` | `0.12.5` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `parking_lot_core` | `0.9.12` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `percent-encoding` | `2.3.2` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `phf` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_codegen` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_generator` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_macros` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_shared` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `pin-project-lite` | `0.2.19` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite |
| `plist` | `1.10.5` | `MIT` | https://github.com/ebarnard/rust-plist/ |
| `png` | `0.18.1` | `MIT OR Apache-2.0` | https://github.com/image-rs/image-png |
| `potential_utf` | `0.1.6` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `powerfmt` | `0.2.1` | `MIT OR Apache-2.0` | https://github.com/jhpratt/powerfmt |
| `precomputed-hash` | `0.1.1` | `MIT` | https://github.com/emilio/precomputed-hash |
| `proc-macro2` | `1.0.107` | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 |
| `quick-xml` | `0.42.0` | `MIT` | https://github.com/tafia/quick-xml |
| `quote` | `1.0.47` | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote |
| `raw-window-handle` | `0.6.2` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/rust-windowing/raw-window-handle |
| `regex` | `1.13.2` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `regex-automata` | `0.4.19` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `regex-syntax` | `0.8.12` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `rustc-hash` | `2.1.5` | `Apache-2.0 OR MIT` | https://github.com/rust-lang/rustc-hash |
| `rustc_version` | `0.4.1` | `MIT OR Apache-2.0` | https://github.com/djc/rustc-version-rs |
| `same-file` | `1.0.6` | `Unlicense/MIT` | https://github.com/BurntSushi/same-file |
| `schemars` | `0.8.22` | `MIT` | https://github.com/GREsau/schemars |
| `schemars_derive` | `0.8.22` | `MIT` | https://github.com/GREsau/schemars |
| `scopeguard` | `1.2.0` | `MIT OR Apache-2.0` | https://github.com/bluss/scopeguard |
| `selectors` | `0.41.0` | `MPL-2.0` | https://github.com/servo/stylo |
| `semver` | `1.0.28` | `MIT OR Apache-2.0` | https://github.com/dtolnay/semver |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde-untagged` | `0.1.9` | `MIT OR Apache-2.0` | https://github.com/dtolnay/serde-untagged |
| `serde_core` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_derive` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_derive_internals` | `0.29.1` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `serde_repr` | `0.1.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/serde-repr |
| `serde_spanned` | `1.1.3` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `serde_with` | `3.25.0` | `MIT OR Apache-2.0` | https://github.com/jonasbb/serde_with/ |
| `serde_with_macros` | `3.25.0` | `MIT OR Apache-2.0` | https://github.com/jonasbb/serde_with/ |
| `serialize-to-javascript` | `0.1.2` | `MIT OR Apache-2.0` | https://github.com/chippers/serialize-to-javascript |
| `serialize-to-javascript-impl` | `0.1.2` | `MIT OR Apache-2.0` | https://github.com/chippers/serialize-to-javascript |
| `servo_arc` | `0.5.0` | `MIT OR Apache-2.0` | https://github.com/servo/stylo |
| `sha2` | `0.11.3` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/hashes |
| `shlex` | `2.0.1` | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex |
| `simd-adler32` | `0.3.10` | `MIT` | https://github.com/mcountryman/simd-adler32 |
| `siphasher` | `1.0.5` | `MIT OR Apache-2.0` | https://github.com/jedisct1/rust-siphash |
| `smallvec` | `1.16.6` | `MIT OR Apache-2.0` | https://github.com/smallvec/smallvec |
| `socket2` | `0.6.7` | `MIT OR Apache-2.0` | https://github.com/rust-lang/socket2 |
| `stable_deref_trait` | `1.2.1` | `MIT OR Apache-2.0` | https://github.com/storyyeller/stable_deref_trait |
| `static_vcruntime` | `3.0.0` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/ChrisDenton/static_vcruntime |
| `string_cache` | `0.11.0` | `MIT OR Apache-2.0` | https://github.com/servo/string-cache |
| `string_cache_codegen` | `0.11.2` | `MIT OR Apache-2.0` | https://github.com/servo/string-cache |
| `strsim` | `0.11.1` | `MIT` | https://github.com/rapidfuzz/strsim-rs |
| `swift-rs` | `1.0.9` | `MIT OR Apache-2.0` | https://github.com/Brendonovich/swift-rs |
| `syn` | `2.0.119` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `syn` | `3.0.10` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `synstructure` | `0.14.0` | `MIT` | https://github.com/mystor/synstructure |
| `sysinfo` | `0.40.5` | `MIT` | https://github.com/GuillaumeGomez/sysinfo |
| `tao` | `0.38.0` | `Apache-2.0` | https://github.com/tauri-apps/tao |
| `tauri` | `2.13.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-build` | `2.8.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-codegen` | `2.8.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-macros` | `2.8.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-runtime` | `2.13.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-runtime-wry` | `2.14.0` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-utils` | `2.11.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri |
| `tauri-winres` | `0.3.7` | `MIT` | https://github.com/tauri-apps/winres |
| `tendril` | `0.5.1` | `MIT OR Apache-2.0` | https://github.com/servo/html5ever |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | `2.0.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `time` | `0.3.55` | `MIT OR Apache-2.0` | https://github.com/time-rs/time |
| `time-core` | `0.1.9` | `MIT OR Apache-2.0` | https://github.com/time-rs/time |
| `time-macros` | `0.2.32` | `MIT OR Apache-2.0` | https://github.com/time-rs/time |
| `tinystr` | `0.8.5` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `tokio` | `1.54.2` | `MIT` | https://github.com/tokio-rs/tokio |
| `toml` | `1.2.3+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_datetime` | `1.1.3+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_parser` | `1.1.7+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_writer` | `1.2.0+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `tray-icon` | `0.27.0` | `MIT OR Apache-2.0` | https://github.com/tauri-apps/tray-icon |
| `typeid` | `1.0.3` | `MIT OR Apache-2.0` | https://github.com/dtolnay/typeid |
| `typenum` | `1.20.1` | `MIT OR Apache-2.0` | https://github.com/paholg/typenum |
| `unicode-ident` | `1.0.27` | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident |
| `ureq` | `3.6.0` | `MIT OR Apache-2.0` | https://github.com/algesten/ureq |
| `ureq-proto` | `0.7.2` | `MIT OR Apache-2.0` | https://github.com/algesten/ureq-proto |
| `url` | `2.5.9` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `urlpattern` | `0.6.0` | `MIT` | https://github.com/denoland/rust-urlpattern |
| `utf8-zero` | `0.8.1` | `MIT OR Apache-2.0` | https://github.com/algesten/utf8-zero |
| `utf8_iter` | `1.1.0` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf8_iter |
| `utf_types` | `1.0.0` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf_types |
| `uuid` | `1.29.3` | `Apache-2.0 OR MIT` | https://github.com/uuid-rs/uuid |
| `version_check` | `0.9.5` | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check |
| `walkdir` | `2.5.1` | `Unlicense/MIT` | https://github.com/BurntSushi/walkdir |
| `web-time` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/daxpedda/web-time |
| `web_atoms` | `0.3.0` | `MIT OR Apache-2.0` | https://github.com/servo/html5ever |
| `window-vibrancy` | `0.8.1` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/tauri-plugin-vibrancy |
| `winnow` | `1.0.5` | `MIT` | https://github.com/winnow-rs/winnow |
| `writeable` | `0.6.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `wry` | `0.58.2` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/wry |
| `yoke` | `0.8.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `yoke-derive` | `0.8.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerofrom` | `0.1.8` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerofrom-derive` | `0.1.8` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerotrie` | `0.2.5` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec` | `0.11.9` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec-derive` | `0.11.7` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zlib-rs` | `0.6.10` | `Zlib` | https://github.com/trifectatechfoundation/zlib-rs |
| `zmij` | `1.0.23` | `MIT` | https://github.com/dtolnay/zmij |
