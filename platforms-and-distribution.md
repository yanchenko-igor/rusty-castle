# Platforms and distributable product

**DRAFT; platform/toolkit choices open.** XBoard's X Window System scope and WinBoard's Windows port are historical product evidence, not automatic rewrite support commitments. Sources: `README:4-10,27-44`.

### PD-01 — Launchable distribution

**B outcomes; scope: approved OS packages; depends: D-03, D-07.** Each approved distribution SHALL include a launchable application, usable default configuration and help. Where desktop integration is approved, game, position and tournament associations SHALL launch the intended behavior. Sources: `Makefile.am:104-110,125-149`; `xboard.xml:3-66`; `doc/xboard.texi:4191-4218`.

**Scenario S-PD-01:** Install the eventual package in a clean supported environment, launch and open each associated fixture; observe usable defaults and correct file interpretation. Remove it using the approved packaging mechanism; observe package-owned integration removed according to that platform's policy. Removal behavior is proposed, not a historical guarantee.

### PD-02 — Assets, localization, and release contents

**B inventory plus P provenance policy; scope: distribution materials; depends: D-03, D-11.** The release SHALL enumerate required manuals, translations, configuration, icons, themes and sounds, and SHALL record provenance/license permission for every shipped asset. Missing optional translations SHOULD fall back coherently to the approved default language. Sources: `Makefile.am:104-110,125-149`; `doc/release.org:2-13`; `COPYRIGHT:15-47`.

**Scenario S-PD-02:** Inspect a candidate package against its manifest; observe all required resources present and each asset associated with its permitted distribution terms. Select an incomplete supported locale; observe readable fallback labels rather than missing-resource failures. Fresh code alone grants no permission to copy existing artwork, sound or documentation.
