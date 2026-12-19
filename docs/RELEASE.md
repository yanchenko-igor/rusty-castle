# Release preparation

## Branding decisions

| Item | Value |
| --- | --- |
| Product name | **Rusty Castle** |
| Crate / binary | `rusty-castle` |
| Application ID | `io.github.yanchenko_igor.RustyCastle` |
| Repository | `https://github.com/yanchenko-igor/rusty-castle` |
| Data directory | `$XDG_DATA_HOME/rusty-castle` |
| Config directory | `$XDG_CONFIG_HOME/rusty-castle` |
| PGN event tag | `Rusty Castle` |
| Source license | MIT |
| Binary license | GPL-3.0-or-later (Shakmaty) |

`rs-board` remains the historical/internal name only in the pre-release data
directory. On first launch, the app copies
`rs-board/preferences.conf` and `rs-board/history.sqlite3` into the branded
directories without overwriting existing files.

The application ID uses the confirmed GitHub account `yanchenko-igor`. Change
it now if the public repository will live under a different account; changing
it after a release breaks desktop integration and settings identity.

## Assets

- `data/io.github.yanchenko_igor.RustyCastle.desktop` — desktop entry.
- `data/io.github.yanchenko_igor.RustyCastle.metainfo.xml` — AppStream metadata.
- `data/icons/hicolor/scalable/apps/io.github.yanchenko_igor.RustyCastle.svg` — app icon.
- `LICENSE` — license notice; `LICENSE-MIT` contains the source license. `docs/LICENSING.md` explains the GPL consequence of
  distributing binaries that link Shakmaty.

## Arch Linux package

A local PKGBUILD lives in `packaging/arch/`. It builds the current committed
checkout, installs the binary, desktop entry, AppStream metadata, icon, and
license notices:

```sh
cd packaging/arch
makepkg -si
```

The package declares the binary license (`GPL-3.0-or-later` because of
Shakmaty), while the source remains MIT; `docs/LICENSING.md` explains the
distinction.

Online play uses the optional `tailcat` CLI from AUR. It is intentionally an
optional dependency: the rest of the application works without it.

For an AUR/release package, replace the local `git+file://` source with the
GitHub release tarball:

```sh
source=("$pkgname-$pkgver.tar.gz::https://github.com/yanchenko-igor/rusty-castle/archive/v$pkgver.tar.gz")
```

## Remaining before the first public release

1. GitHub account confirmed: `yanchenko-igor`; repository `rusty-castle`.
2. Add real screenshots to the AppStream metadata.
3. Add a Flatpak manifest and verify the build in a Flatpak sandbox.
4. Generate PNG icon sizes (16–512 px) or rely on the scalable icon.
5. CI is configured in `.github/workflows/ci.yml` and
   `.forgejo/workflows/ci.yaml` for pushes and pull requests: formatting, clippy,
   tests, and a release build in an Arch Linux container.
6. Decide whether the binary is distributed through Flathub, GitHub Releases,
   or both.
7. Tag `v0.1.0` only after the app ID and product name are final.
8. Keep `forgejo.local` as a private working remote; the public remote should be
   GitHub.

## Product copy

> Rusty Castle is a GTK4 desktop chess application for playing, analysing, and
> reviewing games with UCI engines. It stores finished games and engine reviews
> locally, supports clocks, captured material, and per-side move-quality
> statistics, and runs as a native Rust application.
