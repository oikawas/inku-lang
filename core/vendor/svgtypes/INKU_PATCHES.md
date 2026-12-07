# inku changes to svgtypes 0.16.2

This directory vendors the published `svgtypes 0.16.2` crate from
<https://crates.io/crates/svgtypes/0.16.2>, which usvg 0.50.0 requires
(2026-12-08, with resvg 0.50.0). The upstream MIT and Apache-2.0
licenses are included unchanged. Cargo registry metadata, `Cargo.toml.orig`,
the upstream `CHANGELOG.md` (its bare date links fail the repository's docs
gate) and the upstream crate's standalone lockfile are omitted;
`core/Cargo.lock` pins dependencies. `core/Cargo.toml` puts it in place of the
crates.io svgtypes with `[patch.crates-io]`, and `inku-render` pins `=0.16.2`, so a lockfile with a
second, unpatched svgtypes cannot resolve.

## Why (I-733, 2026-11-07)

svgtypes is `no_std` and, with its `std` feature, called the float methods of
std that a std kurbo brought into scope: `cos`, `sin` and `tan` for a
transform's `rotate`, `skewX` and `skewY`, and `round` for colors. Those call
the host's C library, whose answers differ between hosts in the last bit.
With the vendored kurbo always `no_std` (see `../kurbo/INKU_PATCHES.md`), those
methods are not in scope at all.

## The change

- `src/color.rs` and `src/transform.rs` import `kurbo::common::FloatFuncs`
  whatever the features (their `feature = "std"` test reads
  `feature = "inku-host-std"`, a feature nobody enables), so svgtypes computes
  with kurbo's libm functions.
- `Cargo.toml` declares `inku-host-std = []`. The other features are as
  upstream.

0.16.2 adds `hwb()` colours and angle units for a hue, whose `round` and
`to_degrees` go through the same `FloatFuncs` and core; its `%` is exact on
every host. The parsing behind `Transform` and `NumberListParser`, which
`inku-render` reads, is unchanged from 0.16.1 (0.16.2's change to the shared
stream concerns CSS identifiers only).

How to check after an upgrade: build svgtypes with
`scripts/rust-toolchain.sh rustc -p svgtypes --lib -- -D unused_imports`. If
std's float methods came back into scope, the `FloatFuncs` imports would
become unused.
