# Scope and approval boundaries

**DRAFT — no implementation authorized.** Preserve useful user outcomes across local chess, authoring, engine operation, server play, and distribution. Exact menus, binary identity, legacy architecture, known bugs, and byte-identical presentation are not goals. Copying source or assets is outside this task.

## Decisions awaiting product approval

| ID | Unresolved choice and consequences |
|---|---|
| D-01 | Release feature allocation. Broad compatibility costs more than a smaller validated first release. Applies to every requirement. |
| D-02 | Language/toolkit/architecture. None selected; approve after behavioral scope. |
| D-03 | Supported OS and distribution targets, including Windows parity. Wider coverage requires platform-specific evidence. |
| D-04 | Per-variant normative rule profiles and legality authority. Names alone cannot establish correct rules. |
| D-05 | Native versus adapter-mediated UCI/USI/UCCI; CECP v1 retention; remote engine launch. Native support adds protocol responsibility; adapters add distribution dependencies. |
| D-06 | ICS server profiles, transport, login, helper support, and reconnection policy. No live service compatibility promised. |
| D-07 | Old CLI/configuration/file dialect compatibility and migration. Exact compatibility increases legacy surface. |
| D-08 | Tournament persistence format and cooperating-instance concurrency, including old shared-file compatibility. |
| D-09 | Optional CMail, pxboard, Zippy, old position/game formats, KIF dialects, and EPD/book scope. |
| D-10 | Accessibility target and supported assistive technologies. Proposed requirements need explicit approval. |
| D-11 | New asset sourcing, permitted reuse, licensing, and translation coverage. |

## Scope contract

### SCP-01 — Declare capability boundaries

**P; scope: each release; depends: D-01, D-03.** The product SHALL publish its supported modes, formats, variants, protocols, and platforms, and SHALL identify unsupported selections before starting their operation. Sources: `README:4-10,27-44`; `doc/xboard.texi:267-280,4228-4296` (motivation).

**Scenario S-SCP-01:** Given a release excluding ICS, request ICS mode; observe a clear unsupported-capability result rather than an apparent connected session.

## Candidate roadmap, proposed only

1. Minimum usable core: ordinary chess, local board/game navigation, PGN/FEN, basic preferences and usable interaction.
2. Engine/authoring: engine play, clocks, analysis, training, annotations and book operations selected for approval.
3. Variants/tournaments/ICS: independently validated rule and server profiles; tournament recovery and concurrency policy.
4. Optional legacy: separately approve correspondence mail, piping helpers, automation, old dialects and compatibility layers.

These are sequencing candidates without dates, commitments, or automatic feature approval. Accessibility and data integrity apply to whichever capabilities ship, rather than being deferred by the sequence.
