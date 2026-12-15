# Acceptance index and evidence plan

**DRAFT — scenarios specified, none executed.** This is a review index, not an executable acceptance suite. Each scenario is defined alongside its requirement, including input, action and expected observation. All requirements depend on D-01; additional dependencies appear in their domain contracts. D-02 gates implementation selection, not these behavioral outcomes.

## Requirement-to-scenario index

| Requirement | Domain / definition | Acceptance scenario |
|---|---|---|
| SCP-01 | [Scope](scope.md) | S-SCP-01 |
| GM-01 | [Games](game-model-and-variants.md) | S-GM-01 |
| GM-02 | [Games](game-model-and-variants.md) | S-GM-02 |
| GM-03 | [Games](game-model-and-variants.md) | S-GM-03 |
| GM-04 | [Variants](game-model-and-variants.md) | S-GM-04 |
| GM-05 | [Extended positions](game-model-and-variants.md) | S-GM-05 |
| FN-01 | [Interchange](files-and-notation.md) | S-FN-01 |
| FN-02 | [Collections](files-and-notation.md) | S-FN-02 |
| FN-03 | [Integrity](files-and-notation.md) | S-FN-03 |
| FN-04 | [Legacy dialects](files-and-notation.md) | S-FN-04 |
| FN-05 | [Books/EPD](files-and-notation.md) | S-FN-05 |
| EN-01 | [Lifecycle](engines-and-protocols.md) | S-EN-01 |
| EN-02 | [Protocols](engines-and-protocols.md) | S-EN-02 |
| EN-03 | [Rejection](engines-and-protocols.md) | S-EN-03 |
| EN-04 | [Analysis/training](engines-and-protocols.md) | S-EN-04 |
| EN-05 | [Tournaments](engines-and-protocols.md) | S-EN-05 |
| IC-01 | [Server actions](ics.md) | S-IC-01 |
| IC-02 | [Server inspection](ics.md) | S-IC-02 |
| IC-03 | [Server robustness](ics.md) | S-IC-03 |
| CF-01 | [Persistence](configuration-and-cli.md) | S-CF-01 |
| CF-02 | [Launch](configuration-and-cli.md) | S-CF-02 |
| LG-01 | [Correspondence](configuration-and-cli.md) | S-LG-01 |
| LG-02 | [Legacy helpers](configuration-and-cli.md) | S-LG-02 |
| UI-01 | [Input](interaction-and-accessibility.md) | S-UI-01 |
| UI-02 | [Views](interaction-and-accessibility.md) | S-UI-02 |
| UI-03 | [Accessibility](interaction-and-accessibility.md) | S-UI-03 |
| PD-01 | [Packages](platforms-and-distribution.md) | S-PD-01 |
| PD-02 | [Resources](platforms-and-distribution.md) | S-PD-02 |

## Evidence required before acceptance

Product review assigns each requirement to a release or explicitly defers it, resolves blocking decisions, and separates approved baseline behavior from proposed changes. For each selected contract, prepare named local fixtures and record actual observations, platform/profile, failure cases and deviations. One broad scenario is a minimum review example, not exhaustive conformance coverage.

Priority fixtures are nonstandard-start PGN round trip and two-game append; variation/Revert; training correct/wrong guesses; rejected-engine-move rollback; settings persistence with volatile selections excluded; and paused ICS inspection. Then expand per approved rule, dialect, protocol and platform profile. Engine and ICS checks use controllable local peers; live accounts or external services are not prerequisites for deterministic acceptance.

Unresolved semantics include exotic rule profiles, KIF coverage, remote engine execution, ICS transport/reconnect policy, tournament file concurrency and exact legacy CLI migration. No security or performance threshold is invented here. No build, install, runtime, network, or implementation test was performed while drafting this package.
