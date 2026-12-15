# Fresh implementation behavioral specification

## Standalone package

This directory contains specifications and an initial Rust scaffold. Reading the specifications requires no XBoard checkout, source code, build tools, or application assets.

Historical citations such as `doc/xboard.texi:123-135` and `engine-intf.html:427-499` refer to the original XBoard repository at commit `6c0da5606ea6e49289b03ad51c324f1e9c0f12e5`. They are provenance references, not paths expected to exist in this project. Original manuals and code are intentionally not bundled. The previous `doc/gtk3-port.org` plan is likewise not part of this package or its requirements.

Standalone does not mean implementation-complete: the decisions in [scope.md](scope.md), normative variant rule profiles, protocol profiles, and concrete acceptance fixtures still need to be resolved or supplied. Requirements must not be inferred from unavailable historical citations. Expand approved behavior into this package before delegating implementation that depends on missing detail.

**DRAFT for product approval — unimplemented; no runtime verification.** This package covers the entire application's behavioral surface. Coverage is an inventory for decisions, not approval to ship every feature in release 1.

“Clean room” here means a fresh implementation informed by existing behavior, documentation, and source inspection, without copying implementation code. It does **not** mean formal legal clean-room isolation or establish legal independence. Asset reuse requires a separate decision. No language, toolkit, platform, architecture, or implementation work is approved.

## Development scaffold

The selected direction is Rust with GTK4/gtk-rs. The scaffold is a headless
library with domain, application, adapter, and presentation boundaries; there
is no GUI executable or GTK dependency yet. The original draft statements below
describe the specification package before scaffolding was authorized.

Run `cargo test --offline --no-run` to check compilation and
`cargo test --offline --test acceptance` to observe the intentionally failing
acceptance seeds. Run `cargo fmt --check` for formatting.

Tests cover GM-01 local moves, GM-02 history inspection, FN-01 FEN import,
FN-03 rejection integrity, and EN-01/02 protocol initialization. They are not
exhaustive conformance coverage. Move/FEN fixtures provisionally use ordinary
chess with the FEN en-passant target retained after a double pawn move.
Protocol initialization fixtures are proposed profiles requiring confirmation
against normative references during Stage 0; they do not establish conformance.
The opaque FEN-backed position is temporary scaffold storage, not the final
variant-capable domain model. Feature methods return explicit unimplemented
errors rather than pretend to succeed. Tests must remain RED for this task.

See [PLAN.md](PLAN.md) for staged delivery. No live engine, network connection,
file persistence, or UI behavior is implemented by this scaffold.

## Reading order

1. [Scope and decisions](scope.md): approve boundaries before choosing technology.
2. [Capability matrix](capability-matrix.md): check application-wide coverage.
3. Domain contracts: [game model](game-model-and-variants.md), [files](files-and-notation.md), [engines](engines-and-protocols.md), [ICS](ics.md), [configuration](configuration-and-cli.md), [interaction](interaction-and-accessibility.md), [distribution](platforms-and-distribution.md).
4. [Acceptance and traceability](acceptance-and-traceability.md): identify required evidence.

## How to interpret requirements

Each numbered requirement is a behavioral contract with its own source and acceptance scenario. **B** means documented baseline, **P** means proposed improvement, and **C** means conditional legacy capability. All are draft, unimplemented, and unverified. SHALL is mandatory **if that requirement is approved for the target release**; SHOULD allows an explicitly recorded product exception. Scenarios describe future observations, not executed tests. Sources are repository-relative `path:line-range` references at baseline `6c0da560`; proposed requirements cite motivation, not proof of existing behavior.

Decision IDs identify unresolved policy. Cross-links to the acceptance index are intentionally centralized to keep review short. Manuals take precedence over inferred implementation details; conflicts remain open. `doc/gtk3-port.org` is a separate plan, not rewrite scope authority.
