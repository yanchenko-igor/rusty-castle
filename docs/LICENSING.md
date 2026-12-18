# Licensing

## Rusty Castle source

The original source code in this repository is licensed under **MIT**.
See `LICENSE-MIT`.

## Shakmaty and binary distribution

Rusty Castle depends on [Shakmaty](https://crates.io/crates/shakmaty), which is
licensed under **GPL-3.0-or-later**. Rust links dependencies into the executable,
so a binary that includes Shakmaty is a combined work and must be distributed
under GPL-3.0-or-later.

The source-only repository can remain MIT because it does not
redistribute Shakmaty; consumers fetch Shakmaty separately under its own
license. If you build and distribute a binary, that binary is GPL-3.0-or-later
even though the original source is permissively licensed.

`data/io.github.yanchenko_igor.RustyCastle.metainfo.xml` therefore declares
`GPL-3.0-or-later` for the packaged application. This is the license of the
shipping binary, not a change to the source license.

If the Shakmaty dependency is replaced with a permissively licensed rules
library, the binary licensing note can be simplified.
