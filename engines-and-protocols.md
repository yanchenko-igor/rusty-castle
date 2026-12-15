# Engine operation and tournaments

**DRAFT.** CECP evidence is local and inspectable. Native UCI, USI and UCCI conformance is not established by adapter documentation; their normative external contracts remain to be acquired if selected.

### EN-01 — Engine lifecycle and capabilities

**B; scope: local CECP engine sessions; depends: D-05.** The application SHALL support engine selection, human-engine and engine-engine play, line-based process communication, feature negotiation, position/move/result exchange, and declared resources/options. Unsupported optional actions SHALL reflect negotiated capabilities. Sources: `doc/xboard.texi:84-96,1180-1429`; `engine-intf.html:112-119,427-499,736-862,1034-1149,1199-1268`.

**Scenario S-EN-01:** Use a local scripted engine advertising variants/options but no analysis; initialize and play a legal reply. Observe negotiated options, correct board update, and unavailable analysis. Complete a game and start another; observe correct new-game state with no previous-game move applied.

### EN-02 — Other protocols and remote launch

**B, conditional selection; scope: adapters/remote engines; depends: D-05.** The application SHALL identify required adapters and SHALL report unavailable launch dependencies. Native protocol support or remote launch SHALL be claimed only for approved profiles. Sources: `doc/xboard.texi:2652-2674,2795-2838,4395-4405`.

**Scenario S-EN-02:** Select an adapter-backed profile with its adapter missing; observe actionable launch failure. For each approved profile, replay its local launch/handshake fixture and observe the declared connected state; unapproved remote launch remains unavailable.

### EN-03 — Rejection and interruption

**B rollback plus P failure policy; scope: engine sessions.** Engine-rejected moves SHALL be retracted with feedback. On process failure, the application SHOULD retain the last accepted game and SHALL cease presenting the engine as active. Sources: `engine-intf.html:1618-1637`; `doc/xboard.texi:4701-4705` (failure retention is proposed).

**Scenario S-EN-03:** Submit a move then return `Illegal move: e2e4` from the fixture; observe rollback and feedback. Terminate the fixture process; observe inactive status and retained accepted history under the proposed policy.

### EN-04 — Analysis and training

**B; scope: capable engines/loaded games.** The application SHALL analyze selected positions, expose thinking/PVs, support game annotation with score/depth and PV alternatives, and implement training guesses without normal navigation. Sources: `doc/xboard.texi:648-682,962-1048`.

**Scenario S-EN-04:** Analyze a loaded line; observe score/depth comments and PV alternatives. In training, guess correctly and observe the recorded move plus opponent response; guess incorrectly and observe an error without advancement. Navigation controls remain disabled.

### EN-05 — Matches and tournament continuity

**B; scope: approved tournament forms; depends: D-08, D-09.** The application SHALL support round-robin, gauntlet, cycles, paired openings and optional external Swiss pairing. Reopening progress SHALL restore saved parameters. Upgrade SHALL affect future games; replacement SHALL invalidate/replay the replaced participant's earlier games. Cooperating runs SHALL honor approved round/cycle synchronization. Source: `doc/xboard.texi:1975-2123`.

**Scenario S-EN-05:** Interrupt a fixture tournament and reopen it with contradictory dialog parameters; observe saved parameters restored and completed results retained. Compare upgrade versus replacement; observe only replacement schedules earlier games again. Under the approved concurrency profile, run two local workers and observe each assignment completed once and the configured barrier respected. Shared-file compatibility is unresolved, not assumed.
