# Sabanet 1524 Support RPG — Design Specification

**Date:** 2026-11-29  
**Project:** `isp-support-mini-game` (Rust CLI / TUI Application)  
**Target Domain:** Sabanet (`Neda Gostar Saba`, `AS39501`) ISP / FCP Technical Support & NOC Simulation  
**UI Language:** Full English (with authentic Sabanet product names and telecom identifiers)

---

## 1. Overview & Goals

**Sabanet 1524 Support RPG** is a single-player terminal workstation RPG built in Rust (`ratatui` + `crossterm`) that trains players on the real-world workflow, software tools, technical diagnostics, and workplace pressures of an Iranian FCP/ISP support desk modeled on Sabanet.

Rather than functioning as a static multiple-choice quiz, every customer call runs against a live hidden network state. Players juggle a simulated `Issabel`-style CTI softphone, `ecare`/CRM portal, `IBSng` AAA console, `Huawei` DSLAM/GPON OLT Access NMS, `TR-069/GenieACS` view, customer CPE web-UI coaching, `Zabbix` NOC outage board, and a real diagnostics terminal (`ping`, `mtr`, `nslookup`, `mtu-probe`, `sip-check`, L2/NOC CLI).

### Explicit Non-Goals (v1 Scope Boundary)
- No real network packet emission or live connections to external ISP infrastructure; all telemetry and CLI outputs are computed deterministically by the local simulation engine.
- No audio synthesis or voice playback.
- No Persian/RTL terminal text rendering (full English UI prevents cross-terminal BiDi alignment bugs).
- No multiplayer, web server, or external database dependency.

---

## 2. RPG Progression, Stats & Consequence Systems

### 2.1 Career Ranks & Unlock Progression
A campaign spans consecutive work shifts (~6 calls or 12 shift minutes per shift) across **4 ranks**, promoted automatically at shift wrap-up once XP, QA, and FCR thresholds are met:

| Rank | Promotion Gate | Unlocks | Primary Case Pool |
|---|---|---|---|
| **1. 1524 Probation Trainee** | Starting rank | CTI Softphone, CRM/`ecare`, basic `IBSng` view, basic `Access NMS` readouts, `ping`/`nslookup` | ADSL2+/VDSL sync & noise, Error `691` (wrong creds / expired / Ghost Lock), FUP throttle / Walled Garden, Direct Main-Jack isolation, Telecom `20117` landline faults |
| **2. Tier-1 Helpdesk Specialist** | `XP >= 150`, `QA >= 70%`, `FCR >= 65%` | Full `TR-069/ACS` remote ping & reboot, `Customer CPE Coach`, `mtu-probe`, `SabaFiber` FTTH & `TD-LTE` views | `SabaFiber` `LOS` vs `PON` vs `dying-gasp`, `TD-LTE` `RSRP`/`RSRQ`/`SINR` placement & congestion, `MTU 1492/1480` fragmentation, `CGNAT` vs `Static IP`, `24h` Port Release & `CRA 195` threats |
| **3. Tier-2 Technical Ops** | `XP >= 400`, `QA >= 75%`, `FCR >= 70%` | `IBSng` `Kill`/`Clear`/MAC lock, `DSLAM/OLT` `Port Reset` & line profile changes (`Fast Path`/`Interleaved`, `VDSL2 17a/30a`), `mtr --report`, `sip-check`, MikroTik `/ppp active` & RADIUS logs | Stale Ghost Sessions, noisy-line stability vs gaming `Fast Path` trade-offs, `Sabafon`/`Sabatel`/`SIP Trunk` VoIP (`SIP ALG`, `One-Way Audio`, `403`, `408`), Mokhaberat MDF jumper/crosstalk escalations |
| **4. NOC / Enterprise Desk** | `XP >= 750`, `QA >= 80%`, `FCR >= 75%` | Full `Zabbix` incident correlation/ack, `AS39501`/TIC upstream traces, PtP wireless & BGP CLI views | Municipal fiber-cut mass outages, TIC international transit loss, Dedicated SLA PtP wireless (`CCQ`, `Noise Floor`, `NV2 Cell Radius`), BGP (`Idle`, `Active`, `Established` 0-prefix) |

### 2.2 Character Attributes (1–10 Scale)
Players earn **XP** from accurate diagnoses, clean QA compliance, and high FCR, spending skill points between shifts:
- **`Tech` (`T`):** Unlocks `[T#]` technical dialogue checks, surfaces anomaly hints in raw telemetry (e.g., flagging rapid `CRC`/`SES` escalation or core-router ICMP rate-limiting in `mtr`), and unlocks deeper L2/NOC CLI commands.
- **`Empathy` (`E`):** Unlocks `[E#]` de-escalation lines, reduces caller patience drain on hostile calls, and raises success odds when convincing skeptical callers to physically perform a Direct Main-Jack test or inspect fiber patch cords.
- **`Bureaucracy` (`B`):** Unlocks `[B#]` regulatory/escalation dialogue, strengthens Mokhaberat/Field Ops credibility recovery, and mitigates `CRA 195` escalation risk during Port Release or chronic outage disputes.

### 2.3 Survival Gauges & KPIs
- **`Nerves` (0–100%):** Drains when taking hostile calls, receiving `CRA 195` threats, or getting tickets bounced back. Taking a `Tea Break` restores `+25% Nerves` while advancing the shift clock (`+5` shift minutes). Reaching `0% Nerves` forces an early shift termination with a QA penalty.
- **`AHT` (Average Handle Time):** Talk + Hold + ACW wrap-up duration per call.
- **`FCR` (First Call Resolution %):** Calls resolved cleanly without callbacks or unnecessary escalations.
- **`QA Score` (0–100%):** Graded on Caller Authentication compliance, Zabbix outage awareness, evidence accuracy, and clean ACW notes.
- **`CSAT` (1.0–5.0):** Post-call rating driven by resolution correctness, caller patience remaining at hangup, and Empathy interactions.
- **`Mokhaberat Credibility` (0–100%):** Drops when submitting bogus or under-evidenced MDF/Field dispatches; below `40%`, telecom/field tickets require stricter verification or risk rejection.
- **`CRA 195 Risk` (`Low` / `Elevated` / `Audit`):** Escalates if `Port Release (24h SLA)` requests or chronic outages are mishandled; hitting `Audit` deducts end-of-shift QA and triggers mandatory audit cases.

### 2.4 Delayed Ripple Consequences
Shortcut decisions schedule `DelayedConsequence` events `1–3` shifts in the future:
- Enabling `Fast Path` on an unstable copper line (`SNR < 9.0 dB`) yields an immediate `5.0 CSAT` from a gamer, then spawns an angry repeat caller (`30+ drops/day`) and `-15% QA` two shifts later.
- Dispatching a Field Technician or Mokhaberat MDF ticket without isolating indoor wiring triggers a **Bounced Ticket** next shift (`-15% Mokhaberat Credibility`, `-10% QA`).
- Disclosing PPPoE passwords or editing settings without passing Caller Verification risks a random **QA Audit Flag** (`-20% QA`) on shift summary.
- Brushing off a `Port Release` exceeding 24 business hours escalates into a formal **CRA 195** inquiry ticket.

---

## 3. Authentic Call & ACW Workflow

### 3.1 CTI Agent State Machine (`src/sim/state_machine.rs`)
```text
Ready ──(InboundRing)──▶ Ringing ──(Answer)──▶ Talking ◀──(ToggleHold)──▶ Hold
  ▲                                               │
  │                                           (Hangup / Transfer)
  │                                               ▼
Break(Kind) ◀──(TakeBreak)── Ready ◀──(SubmitAcw)── AcwWrapUp
  │                                               │
  └────────────(ShiftClockExpired)────────────────▼
                                              ShiftEnded
```
- **Guards:**
  - `Answer` is valid only in `Ringing`.
  - `Hold` pauses caller patience decay while still ticking shift/AHT clocks modestly; `Hangup` or `Transfer` transitions `Talking`/`Hold` → `AcwWrapUp`.
  - Returning to `Ready` from `AcwWrapUp` requires selecting `Category`, `RootCause`, and `Disposition` (plus satisfying escalation prerequisites).
  - `Break` (`Tea`, `Restroom`, `Coaching`) is accessible only from `Ready`.
  - When the shift clock expires (`ShiftClockExpired`), `Ready` or `Break` transitions directly to `ShiftEnded`; an active call in `Talking`/`Hold` completes cleanly through `AcwWrapUp` before `SubmitAcw` transitions to `ShiftEnded`.

### 3.2 Five-Stage Call Procedure
1. **CTI Ring & Screen Pop:** Displays `Queue: 1524-Tech`, waiting caller count, incoming `Caller ID`, and whether it matches the CRM subscriber's mobile/landline.
2. **Caller Authentication Gate (`Shahkar / ID Check`):** If `Caller ID` is unrecognized *or* the caller asks for sensitive actions (PPPoE password disclosure, `IBSng` `Kill`/`Clear` or MAC unlock, DSLAM profile change, or `Port Release`), the player must trigger `[V] Verify Identity` (confirming Owner Name + National ID last 4 + Service Line) before performing that action. Skipping verification records a `QA Compliance Violation`.
3. **Zabbix Scope Check:** Players inspect the live `Zabbix NOC Ticker` / `[6] Zabbix NOC` board before blaming local CPE hardware. If a matching regional/upstream problem exists, linking the ticket to the Master Incident resolves it cleanly without wasted port resets.
4. **Multi-Tool Investigation & Dynamic Line Reactions:**
   - Callers behave as **unreliable narrators**: they may claim *"I checked all cables"* when a cordless phone or POS terminal is still attached ahead of the splitter, or report *"Wi-Fi is broken"* when `ecare` shows `Walled Garden (Quota Exhausted)`.
   - Coaching actions mutate the live ground-truth state: e.g., persuading a caller to run a **Direct Main-Jack Test** (unplugging splitters/POS/parallel phones) immediately improves live `Access NMS` telemetry (`SNR Margin` jumps from `5.6 dB` to `15.2 dB`; `CRC` ceases climbing).
5. **Disposition & Evidence-Gated Escalation:**
   - **Mokhaberat MDF / Line Fault Ticket:** Requires `DirectMainJackAttempted`, `PortResetAttempted`, and `LineMetricsInspected`. Missing any prerequisite causes immediate rejection or a bounced ticket next shift.
   - **Field Tech Dispatch (SabaFiber / Enterprise):** Requires optical/hardware evidence (`LOS` / `lofi` / `ONT Rx < -28 dBm` or PtP alignment asymmetry) and must NOT be a `dying-gasp` power outage or active regional Zabbix cut.
   - **Telecom `20117` Referral:** Required when caller confirms landline has **no dialtone** (`Dead Landline`), rather than opening a Sabanet port fault.
   - **L2 / NOC Escalation:** Requires reproducible `IBSng`, `MTR`, or `SIP/BGP` evidence (at L1/L2) or linking to active `Zabbix` problem.
   - **ACW Wrap-Up Form:** Player selects `Category`, `RootCause`, `Disposition`, attaches observed `EvidenceTags`, adds optional short work note, and submits.

---

## 4. Simulated Workstation Applications

### 4.1 `[1] CRM / ecare`
- **Identity & Compliance:** `Subscriber ID`, `Owner Full Name`, `National ID (Last 4)`, `Shahkar Verified`, `Registered Mobile`, `Service Phone / Line ID`, `City / Address`, `Auth Badge (Unverified / Verified)`.
- **Topology:** Copper (`Telecom Center`, `MDF`, `Cabinet`, `Post`, `Pair`, `DSLAM IP/Slot/Port`), Fiber (`OLT Host`, `F/S/P`, `ONT-ID`, `ONT SN`), or Wireless (`TD-LTE Cell ID`, `Sector`).
- **Commercial / FUP:** Plan (`ADSL2+`, `VDSL2`, `SabaFiber`, `TD-LTE`, `Dedicated SLA`, `Sabafon/Sabatel/SIP Trunk`), `Status` (`Active`, `FUP Throttled`, `Expired / Walled Garden`, `Port Release Pending (24h SLA)`, `Ranje Pending`), `Intl / Domestic Traffic`, `Expiration Date`, `IP Mode` (`CGNAT` vs `Static IP`).
- **Ticket History & Regulatory:** Prior shift logs (containing real clues or prior-agent oversights) and `CRA 195` status badge.

### 4.2 `[2] IBSng Admin`
Rendered in a crisp, high-contrast tabular style with 3 sub-views:
- **`User Info`:** `User ID`, `Normal Username`, `Group/ISP`, `Credit/Quota`, `Lock Status`, `Limit MAC`, `Static IP`, `Multi-Login Cap`. Actions: `Toggle Lock`, `Clear MAC Binding` (Rank 3+).
- **`Online Users`:** Columns: `User ID | Username | Login Time | Duration | Remote IP | NAS IP | Service | In/Out | Status`. Actions: **`Kill`** (disconnect active NAS session) and **`Clear`** (remove stale *Ghost Session* lock after power/carrier drop).
- **`Connection Logs`:** Columns: `Login Time | Logout Time | Duration | Credit Used | In/Out | Success | NAS | Terminate/Reject Reason` (`Wrong password`, `Simultaneous`, `Credit finished`, `Locked`, `MAC mismatch`, `User-Request`, `Lost-Carrier`, `Idle-Timeout`).

### 4.3 `[3] Huawei Access NMS`
Adapts cleanly to the active subscriber's access technology using authentic Huawei MA5600T/MA5800 output layouts:
- **ADSL2+ / VDSL2 (`display line operation`):**
  - `Channel mode` (`Interleaved` / `Fast`), `Standard` (`G992.5-Annex A/M`, `VDSL2 17a/30a`), `G.INP`, `SRA`, `Actual Rate` vs `Max Attainable Rate (Kbps)`, `SNR Margin (dB)` DS/US, `Attenuation (dB)` DS/US, `Output Power`, `Interleaved Delay`, and `FEC / CRC / ES / SES / UAS` counters.
  - Actions: `Port Reset`, `Switch Profile` (`Fast Path`, `Balanced`, `Stable Cap`, `VDSL 17a/30a` — Rank 3+).
- **SabaFiber GPON (`display ont info` + `display ont optical-info`):**
  - `F/S/P`, `ONT-ID`, `Control flag` (`active`/`deactivated`), `Run state` (`online`/`offline`), `Config/Match state`, `ONT distance(m)`, `SN`, **`Last down cause`** (`dying-gasp`, `los`, `losi`, `lofi`, `-`), plus `ONT Rx power (dBm)`, `Tx power`, `OLT Rx ONT power (dBm)`, `Temperature`, `Voltage`, `Bias Current`.
  - Action: `OLT Port Reset`.
- **TD-LTE & Dedicated PtP:**
  - `TD-LTE`: `CELL_ID`, `Band`, `RSRP (dBm)`, `RSRQ (dB)`, `SINR (dB)`, `Sector Load (%)`; NMS action `Sector Re-attach` (while CPE `Band Lock` / repositioning is coached in `[4] ACS/CPE`).
  - `Enterprise PtP`: `Tx/Rx Signal Chain 0/1 (dBm)`, `Noise Floor`, `SNR`, `Tx/Rx CCQ (%)`, `NV2 Cell Radius`; action `Adjust Channel / Cell Radius` (Rank 4).

### 4.4 `[4] TR-069 / ACS & Customer CPE Coach`
- **GenieACS Panel:** `Last Inform`, `Uptime`, `Firmware`, `WANPPPConnection.1.ExternalIPAddress` (`0.0.0.0` vs `100.64.x.x` CGNAT vs Public Static IP), `Connected LAN/Wi-Fi Hosts`, actions **`Run IPPingDiagnostics`** and **`Remote Reboot`**.
- **Customer CPE Mirror:** Shows the exact menu path and live values the caller sees once coached (`TP-Link TD-W8961N` `Interface Setup > Internet` & `Status > Device Info`; `TD-W9970` `Advanced > Status > DSL Status` & `NAT Forwarding > ALG > SIP ALG`; `Huawei HG8245H/EG8145V5` at `192.168.100.1` `Optical Information` & `WAN Information`; `Huawei B612` at `192.168.8.1`). Note: `TD-W8961N` omits a `SIP ALG` GUI toggle, teaching realistic hardware constraints.

### 4.5 `[5] Diagnostics Terminal CLI`
Command prompt (`ops@sabanet:~$`) with command history (`↑/↓`), `Tab` autocomplete, and deterministic evaluation against current fault + Zabbix state:
- **All Ranks (gradually expanded):**
  - `ping <host>` (latency, jitter, packet loss)
  - `nslookup <domain>` (default Sabanet resolver vs `1.1.1.1`/`8.8.8.8` vs domestic DNS issues)
  - `help` / `clear`
- **Rank 2+:**
  - `mtu-probe <host>` (simulates `ping -f -l 1472` DF fragmentation failures when CPE `MTU = 1500` on PPPoE vs passing at `1492`/`1480`)
- **Rank 3+:**
  - `mtr --report <host>` (full `Loss% | Snt | Last | Avg | Best | Wrst | StDev` table, including realistic **intermediate core-router ICMP rate-limiting** where Hop 3/4 shows `30%` loss while the destination remains `0.0%`, contrasted against genuine transit/TIC packet loss persisting to the final hop)
  - `sip-check` / `asterisk sip peers` (`403 Forbidden`, `408 Request Timeout`, `One-Way Audio` from `SIP ALG`/CGNAT, `Fail2ban` IP ban)
  - `mikrotik ppp active` & `mikrotik log radius` (`Access-Reject`, `Shared Secret`, accounting timeouts)
- **Rank 4:**
  - `bgp summary` / `display bgp peer` (`AS39501` neighbor states: `Idle`, `Active`, `Established` with `0` prefixes)

### 4.6 `[6] Zabbix NOC Board`
- Live table (`Severity | Time | Host | Problem | Duration | Ack`).
- Supports `Acknowledge` (`a`) and `Link Active Ticket to Incident` (`l`) during regional fiber cuts or TIC upstream events.

---

## 5. TUI Layout & Controls (`src/tui/`)

- **Minimum Viewport:** `100x30`. Terminals below this threshold render a centered resize-warning guard instead of clipped panes.
- **Screen Regions:**
  1. **Top Strip (3 lines):** `1524-Tech` CTI state/timers + Queue count + Caller ID badge (left); RPG Rank, Shift/Time, `Nerves`, `FCR`, `QA`, `195 Risk` (right).
  2. **Zabbix Alert Ticker (1–2 lines):** Highest active severity or `All Core Systems Nominal`.
  3. **Main Split (~38% Left / ~62% Right):**
     - Left: `Call Dialogue / Coaching Actions / Patience` (switches seamlessly to `ACW Wrap-Up Form` after hangup).
     - Right: Tabbed Portal Viewport (`[1] CRM`, `[2] IBSng`, `[3] Access NMS`, `[4] ACS/CPE`, `[5] Terminal CLI`, `[6] Zabbix`).
  4. **Footer Hint Bar (1 line):** Context-aware hotkeys (`Tab` switch pane, `1-6` tabs, `v` verify, `h` hold, `t` transfer, `x` hangup, `b` break, `?` Field Manual).
- **Pause-Safe Learning UX:** Opening `?` (**Sabanet Field Manual** — searchable threshold & protocol cheat-sheet) or pressing `b` (`Break`) pauses active call/patience timers; `Hold` pauses caller patience decay during inspection.

---

## 6. Rust Architecture, Data Flow & Error Handling

### 6.1 Crate Dependencies (`Cargo.toml`)
- `ratatui` (TUI layout & widgets)
- `crossterm` (terminal backend & raw-mode events)
- `serde`, `serde_json`, `toml` (scenario loading & career persistence)
- `rand` (seeded PRNG for deterministic procedural shifts & testing)
- `thiserror` (typed domain & I/O errors)

### 6.2 Module Structure
```text
src/
├── main.rs                 # CLI args (--seed, --new-career, --save-path), panic hook, TUI startup
├── save.rs                 # Versioned JSON career save/load ($XDG_DATA_HOME or $HOME/.local/share/sabanet-1524-rpg/save.json)
├── content/
│   ├── mod.rs              # Scenario pack loader (embedded TOML via include_str! so binary works from any CWD)
│   ├── scenarios.rs        # Authored story & delayed-callback case definitions
│   └── generator.rs        # Seeded procedural ticket synthesizer (for endless practice)
├── sim/                    # Pure deterministic engine (ZERO ratatui/crossterm imports)
│   ├── mod.rs              # ShiftEngine facade & SimAction -> Vec<SimEvent> dispatch
│   ├── state_machine.rs    # CtiState FSM & Diagnostic/Escalation gate guards
│   ├── models.rs           # Subscriber, GroundTruthFault, ToolStates, AgentProfile, KPIs
│   ├── diagnostics.rs      # Live telemetry calculators & CLI command evaluators
│   ├── resolution.rs       # ACW grading, XP/KPI/Nerves updates, DelayedConsequence queue
│   └── shift.rs            # 1s tick handler, call arrival queue, Zabbix NOC event timeline
└── tui/
    ├── mod.rs              # Main poll + tick loop
    ├── terminal.rs         # RAII alternate-screen / raw-mode guard
    ├── app.rs              # UI focus, scroll state, CLI input buffer, Field Manual search
    └── views/
        ├── mod.rs
        ├── header.rs       # CTI bar, Agent HUD, Zabbix ticker
        ├── call_acw.rs     # Left pane: Dialogue, Patience, Coaching, ACW form
        ├── portals.rs      # CRM, IBSng, Access NMS, ACS/CPE, Zabbix renderers
        ├── cli_tab.rs      # Diagnostics Terminal renderer
        └── manual.rs       # Searchable Field Manual modal
assets/
└── scenarios/              # Authored TOML scenario packs by rank
```

### 6.3 Data Flow
`crossterm::event::poll(250ms)` produces either a `KeyEvent` (mapped by `tui::app` to a `SimAction` or local UI navigation/CLI input) or a `1s` elapsed `SimAction::Tick`. `sim::ShiftEngine::apply(action)` returns `Result<Vec<SimEvent>, ActionError>`. `tui` renders solely from immutable references to `SimState` + `UiState`, ensuring all simulation rules stay cleanly isolated from rendering.

### 6.4 Error Handling
- **Terminal Safety:** `TerminalGuard` implements `Drop` to leave alternate screen and disable raw mode; a custom panic hook runs the same cleanup before printing backtraces.
- **Domain Errors (`ActionError` via `thiserror`):** Attempts such as `RevealCredentials` before verification, `IbsngClear` on an inactive session, `SubmitMokhaberatTicket` without `DirectMainJackAttempted`, or `RunCliCommand` above current rank return typed errors rendered as non-fatal in-portal alerts or bounced-ticket warnings.
- **Persistence Errors:** Unreadable or schema-mismatched save files produce a clear startup warning offering backup + fresh career without crashing.

---

## 7. Testing & Verification Plan

1. **Unit Tests (`src/sim/`):**
   - `state_machine.rs`: Verify every legal/illegal `CtiState` transition and ACW gate (cannot submit ACW without Category/RootCause/Disposition; Mokhaberat escalation rejects missing `DirectMainJack`/`PortReset`).
   - `diagnostics.rs`: Verify `DirectMainJack` mutates live `SNR Margin` and stops `CRC` growth on home-wiring faults; verify `mtr --report` renders middle-hop ICMP rate-limiting cleanly vs genuine final-hop loss; verify `mtu-probe` fails at `1500` and succeeds at `1492` when `MtuMismatch` is active.
   - `resolution.rs`: Verify Caller Auth violation triggers QA penalty; verify `Fast Path` on noisy line schedules a `DelayedConsequence` callback; verify `dying-gasp` penalized if misclassified as fiber cut.
2. **Headless Shift Integration Tests (`tests/`):**
   - Run full multi-shift scripted playthroughs with fixed `rand` seeds (`Shift 1` → `Rank 2 Promotion` → `DelayedConsequence` arrival), asserting deterministic KPIs, XP, and save/load round-trips.
3. **TUI Snapshot Tests (`ratatui::backend::TestBackend`):**
   - Render all 6 workstation tabs, the ACW wrap-up form, and the Field Manual modal at `100x30`, plus verify the resize-warning screen at `80x24` with zero panics or layout overflows.
