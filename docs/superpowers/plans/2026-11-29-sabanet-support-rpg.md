# Sabanet 1524 Support RPG Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a deterministic, single-player Rust TUI workstation RPG simulating Sabanet (`AS39501`) ISP Tier-1/Tier-2/NOC technical support across 6 realistic interactive tools, an Issabel-style CTI/ACW call lifecycle, and multi-shift RPG consequences.

**Architecture:** A pure deterministic simulation engine (`src/sim/`) owns all state machines, telemetry reactions, CLI diagnostic evaluations, KPI/XP math, and delayed consequences with zero terminal dependencies. A thin `ratatui` + `crossterm` view layer (`src/tui/`) renders immutable `SimState` snapshots and feeds `SimAction` events, while `src/content/` loads embedded Sabanet TOML scenarios and generates seeded procedural calls.

**Tech Stack:** Rust (2024 edition), `ratatui 0.29`, `crossterm 0.28`, `serde 1.0`, `serde_json 1.0`, `toml 0.8`, `rand 0.8`, `thiserror 2.0`.

**Spec:** `docs/superpowers/specs/2026-11-29-sabanet-support-rpg-design.md`

## Global Constraints

- Language & Edition: Rust 2024 edition (`Cargo.toml`).
- Crate dependencies strictly limited to: `ratatui`, `crossterm`, `serde`, `serde_json`, `toml`, `rand`, `thiserror`.
- Strict module isolation: `src/sim/` MUST have zero imports from `ratatui` or `crossterm`.
- Full English UI and dialogue throughout (avoiding RTL/BiDi terminal alignment bugs).
- Minimum TUI viewport: `100x30`; smaller terminals render a resize warning guard.
- Deterministic behavior: all RNG uses `rand::rngs::StdRng` seeded explicitly; zero real network calls or audio synthesis.
- Scenario packs in `assets/scenarios/*.toml` embedded at compile time via `include_str!`.
- Career save path: `$XDG_DATA_HOME/sabanet-1524-rpg/save.json` or `$HOME/.local/share/sabanet-1524-rpg/save.json`, overridable via `--save-path <PATH>`.

---

## File Structure

- `Cargo.toml` — Crate metadata, 2024 edition, and the 7 permitted dependencies.
- `src/lib.rs` — Exports `content`, `save`, `sim`, and `tui` modules for binary and integration tests.
- `src/main.rs` — Parses `--seed`, `--new-career`, and `--save-path`, installs panic hook, loads save/career, and launches TUI.
- `src/save.rs` — Versioned JSON career save/load, XDG path resolution, and corrupt-save `.bak` recovery.
- `src/sim/mod.rs` — `ShiftEngine` public facade (`apply(&mut self, SimAction) -> Result<Vec<SimEvent>, ActionError>`).
- `src/sim/models.rs` — Strongly typed domain models (`Rank`, `AgentProfile`, `ShiftKpis`, `Subscriber`, `IbsngState`, `AccessNmsState`, `Tr069State`, `CpeLocalState`, `ZabbixProblem`, `GroundTruthFault`, `DelayedConsequence`).
- `src/sim/state_machine.rs` — `CtiState` FSM, caller identity verification gate, rank access checks, and ACW escalation prerequisites.
- `src/sim/diagnostics.rs` — Live coaching mutations (`Direct Main-Jack`, `Reseat Fiber`, `SIP ALG`, `MTU 1492`, etc.), IBSng/NMS/TR-069 actions, and CLI command evaluators (`ping`, `mtr --report`, `nslookup`, `mtu-probe`, `sip-check`, `mikrotik`, `bgp`).
- `src/sim/resolution.rs` — ACW grading, KPI/XP/Nerves/195 deltas, promotion checks, and `DelayedConsequence` scheduling.
- `src/sim/shift.rs` — 1s tick handler, incoming call queue, dialogue choice execution with `[T#]`/`[E#]`/`[B#]` checks, and Zabbix outage timeline.
- `src/content/mod.rs` — Loads embedded TOML scenarios and builds shift call queues.
- `src/content/scenarios.rs` — Deserialized TOML scenario structs and case builder.
- `src/content/generator.rs` — Seeded procedural ticket synthesizer across all 4 ranks.
- `src/tui/terminal.rs` — RAII `TerminalGuard` (alternate screen + raw mode) and panic-safe restore.
- `src/tui/app.rs` — `UiState` (pane focus, tab selection `1..=6`, CLI buffer/history, ACW form state, Field Manual search).
- `src/tui/mod.rs` — `250ms` `crossterm::event::poll` + `1s` tick loop and shift-summary interstitial handling.
- `src/tui/views/mod.rs` — Root responsive layout (`>= 100x30` split or resize guard).
- `src/tui/views/header.rs` — CTI softphone bar, Agent HUD, and Zabbix ticker.
- `src/tui/views/call_acw.rs` — Call dialogue/coaching pane and post-hangup ACW wrap-up form.
- `src/tui/views/portals.rs` — Tab renderers for CRM/`ecare`, `IBSng`, `Huawei Access NMS`, `TR-069/CPE`, and `Zabbix NOC`.
- `src/tui/views/cli_tab.rs` — `Diagnostics Terminal CLI` tab renderer.
- `src/tui/views/manual.rs` — Searchable `Sabanet Field Manual` overlay modal.
- `assets/scenarios/rank1_trainee.toml`, `rank2_tier1.toml`, `rank3_tier2.toml`, `rank4_noc.toml` — Authored Sabanet scenario packs.
- `tests/career_integration.rs` — Multi-shift deterministic integration tests (`Trainee` -> `Tier1` promotion, delayed consequences, Zabbix correlation, save/load round-trip).
- `tests/tui_render.rs` — `ratatui::backend::TestBackend` rendering tests at `100x30` and `80x24`.

---

### Task 1: Dependencies, Library Skeleton & Core Domain Models

**Files:**
- Modify: `Cargo.toml`
- Create: `src/lib.rs`
- Create: `src/sim/mod.rs`
- Create: `src/sim/models.rs`

**Interfaces:**
- Consumes: none (foundation task).
- Produces: `pub mod sim::models` exposing `Rank`, `Skill`, `AgentStats`, `AgentProfile`, `ShiftKpis`, `Cra195Risk`, `ServiceTech`, `AccountStatus`, `CpeModel`, `AccessTopology`, `IbsngState`, `IbsngSession`, `IbsngLogEntry`, `IbsngRejectReason`, `DslProfile`, `OntDownCause`, `AccessNmsState`, `Tr069State`, `CpeLocalState`, `ZabbixSeverity`, `ZabbixProblem`, `GroundTruthFault`, `CallerMood`, `EvidenceTag`, `TicketCategory`, `RootCauseCode`, `Disposition`, `BreakKind`, `CtiState`, `DelayedConsequenceKind`, `DelayedConsequence`, `Subscriber`, `DialogueOption`, `ActiveCall`, `ActionError`, `SimEvent`.

- [ ] **Step 1: Update `Cargo.toml` and create `src/lib.rs` + `src/sim/mod.rs` + failing test in `src/sim/models.rs`**

Update `Cargo.toml`:
```toml
[package]
name = "isp-support-mini-game"
version = "0.1.0"
edition = "2024"

[dependencies]
crossterm = "0.28"
rand = "0.8"
ratatui = "0.29"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
thiserror = "2.0"
toml = "0.8"
```

Create `src/lib.rs`:
```rust
pub mod sim;
```

Create `src/sim/mod.rs`:
```rust
pub mod models;
```

Create `src/sim/models.rs` with initial test:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_promotion_thresholds_enforce_xp_qa_and_fcr() {
        let mut profile = AgentProfile::new();
        assert_eq!(profile.rank, Rank::Trainee);

        let low_qa = ShiftKpis {
            calls_handled: 6,
            total_handle_secs: 600,
            fcr_count: 5,
            qa_score: 65,
            csat_sum: 24.0,
            csat_count: 6,
        };
        profile.xp = 200;
        assert_eq!(profile.eligible_promotion(&low_qa), None);

        let passing = ShiftKpis {
            qa_score: 75,
            ..low_qa
        };
        assert_eq!(profile.eligible_promotion(&passing), Some(Rank::Tier1));
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test sim::models::tests::rank_promotion_thresholds_enforce_xp_qa_and_fcr`
Expected: FAIL with missing types `AgentProfile`, `Rank`, `ShiftKpis`.

- [ ] **Step 3: Write minimal implementation in `src/sim/models.rs`**

```rust
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Rank {
    Trainee = 1,
    Tier1 = 2,
    Tier2 = 3,
    NocEnterprise = 4,
}

impl Rank {
    pub fn next(self) -> Option<Self> {
        match self {
            Rank::Trainee => Some(Rank::Tier1),
            Rank::Tier1 => Some(Rank::Tier2),
            Rank::Tier2 => Some(Rank::NocEnterprise),
            Rank::NocEnterprise => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Rank::Trainee => "1524 Probation Trainee",
            Rank::Tier1 => "Tier-1 Helpdesk Specialist",
            Rank::Tier2 => "Tier-2 Technical Ops",
            Rank::NocEnterprise => "NOC / Enterprise Desk",
        }
    }

    pub fn promotion_gate(self) -> Option<(u32, i32, u32)> {
        match self {
            Rank::Trainee => Some((150, 70, 65)),
            Rank::Tier1 => Some((400, 75, 70)),
            Rank::Tier2 => Some((750, 80, 75)),
            Rank::NocEnterprise => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skill {
    Tech,
    Empathy,
    Bureaucracy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStats {
    pub tech: u8,
    pub empathy: u8,
    pub bureaucracy: u8,
}

impl Default for AgentStats {
    fn default() -> Self {
        Self {
            tech: 2,
            empathy: 2,
            bureaucracy: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cra195Risk {
    Low,
    Elevated,
    Audit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShiftKpis {
    pub calls_handled: u32,
    pub total_handle_secs: u64,
    pub fcr_count: u32,
    pub qa_score: i32,
    pub csat_sum: f32,
    pub csat_count: u32,
}

impl Default for ShiftKpis {
    fn default() -> Self {
        Self {
            calls_handled: 0,
            total_handle_secs: 0,
            fcr_count: 0,
            qa_score: 100,
            csat_sum: 0.0,
            csat_count: 0,
        }
    }
}

impl ShiftKpis {
    pub fn fcr_percent(&self) -> u32 {
        if self.calls_handled == 0 {
            100
        } else {
            (self.fcr_count * 100) / self.calls_handled
        }
    }

    pub fn avg_aht_secs(&self) -> u64 {
        if self.calls_handled == 0 {
            0
        } else {
            self.total_handle_secs / self.calls_handled as u64
        }
    }

    pub fn avg_csat(&self) -> f32 {
        if self.csat_count == 0 {
            5.0
        } else {
            self.csat_sum / self.csat_count as f32
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentProfile {
    pub rank: Rank,
    pub shift_number: u32,
    pub xp: u32,
    pub skill_points: u8,
    pub stats: AgentStats,
    pub nerves: i32,
    pub mokhaberat_credibility: i32,
    pub cra_195_risk: Cra195Risk,
}

impl Default for AgentProfile {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentProfile {
    pub fn new() -> Self {
        Self {
            rank: Rank::Trainee,
            shift_number: 1,
            xp: 0,
            skill_points: 0,
            stats: AgentStats::default(),
            nerves: 100,
            mokhaberat_credibility: 75,
            cra_195_risk: Cra195Risk::Low,
        }
    }

    pub fn eligible_promotion(&self, kpis: &ShiftKpis) -> Option<Rank> {
        let (min_xp, min_qa, min_fcr) = self.rank.promotion_gate()?;
        if self.xp >= min_xp && kpis.qa_score >= min_qa && kpis.fcr_percent() >= min_fcr {
            self.rank.next()
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceTech {
    Adsl2Plus,
    Vdsl2,
    SabaFiber,
    TdLte,
    DedicatedSla,
    VoipSabafon,
    VoipSabatel,
    VoipSipTrunk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountStatus {
    Active,
    FupThrottled,
    ExpiredWalledGarden,
    PortReleasePending { hours_elapsed: u32 },
    RanjePending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpeModel {
    TpLinkW8961N,
    TpLinkW9970,
    HuaweiHg8245H,
    HuaweiB612,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessTopology {
    Copper {
        center: String,
        mdf: String,
        cabinet: String,
        pair: String,
        dslam_port: String,
    },
    Fiber {
        olt_host: String,
        fsp: String,
        ont_id: u8,
        ont_sn: String,
    },
    TdLte {
        cell_id: String,
        sector: String,
        band: String,
    },
    EnterprisePtP {
        pop_site: String,
        link_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IbsngRejectReason {
    WrongPassword,
    Simultaneous,
    CreditFinished,
    Locked,
    MacMismatch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IbsngSession {
    pub session_id: String,
    pub username: String,
    pub remote_ip: String,
    pub nas_ip: String,
    pub login_time: String,
    pub duration_secs: u64,
    pub is_ghost_lock: bool,
    pub in_mb: u32,
    pub out_mb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbsngLogEntry {
    pub time: String,
    pub nas_ip: String,
    pub success: bool,
    pub reason: String,
    pub terminate_cause: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IbsngState {
    pub user_id: u32,
    pub username: String,
    pub group: String,
    pub remaining_gb: f32,
    pub locked: bool,
    pub mac_bound: Option<String>,
    pub static_ip: Option<String>,
    pub multi_login_cap: u8,
    pub active_session: Option<IbsngSession>,
    pub logs: Vec<IbsngLogEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DslProfile {
    Interleaved,
    FastPath,
    Balanced,
    StableCap,
    Vdsl17a,
    Vdsl30a,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OntDownCause {
    None,
    DyingGasp,
    Los,
    Losi,
    Lofi,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AccessNmsState {
    Copper {
        oper_up: bool,
        standard: String,
        channel_mode: DslProfile,
        g_inp: bool,
        sra: bool,
        ds_rate_kbps: u32,
        ds_max_kbps: u32,
        us_rate_kbps: u32,
        ds_snr_db: f32,
        us_snr_db: f32,
        ds_att_db: f32,
        us_att_db: f32,
        fec: u32,
        crc: u32,
        es: u32,
        ses: u32,
        uas: u32,
    },
    Fiber {
        control_active: bool,
        run_online: bool,
        match_state: bool,
        distance_m: u32,
        last_down_cause: OntDownCause,
        ont_rx_dbm: f32,
        tx_dbm: f32,
        olt_rx_dbm: f32,
        temp_c: i32,
        voltage_v: f32,
        bias_ma: u16,
    },
    TdLte {
        cell_id: String,
        band: String,
        rsrp_dbm: i32,
        rsrq_db: i32,
        sinr_db: i32,
        sector_load_pct: u8,
    },
    PtP {
        ch0_dbm: i32,
        ch1_dbm: i32,
        noise_floor_dbm: i32,
        ccq_tx_pct: u8,
        ccq_rx_pct: u8,
        nv2_cell_radius_km: u8,
        actual_distance_km: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tr069State {
    pub last_inform_mins_ago: u32,
    pub uptime_secs: u64,
    pub firmware: String,
    pub external_ip: String,
    pub connected_hosts: u8,
    pub last_ping_loss_pct: Option<u8>,
    pub last_ping_avg_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpeLocalState {
    pub model: CpeModel,
    pub wan_mode: String,
    pub vpi_vci: Option<(u8, u16)>,
    pub mtu: u16,
    pub sip_alg_enabled: bool,
    pub wifi_24ghz_only: bool,
    pub vpn_active: bool,
    pub dns_servers: (String, String),
    pub splitter_bypassed: bool,
    pub main_jack_tested: bool,
    pub fiber_cord_reseated: bool,
    pub modem_repositioned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ZabbixSeverity {
    Warning,
    Average,
    High,
    Disaster,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZabbixProblem {
    pub id: String,
    pub severity: ZabbixSeverity,
    pub host: String,
    pub problem: String,
    pub duration_mins: u32,
    pub acked: bool,
    pub matches_region: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroundTruthFault {
    WrongPppoePassword,
    GhostSessionLock,
    QuotaExhaustedWalledGarden,
    HomeSplitterOrPosNoise,
    DeadLandline20117,
    Wifi24GhzOrVpnBottleneck,
    FiberPatchCordLooseOrBent,
    FiberCustomerPowerOutageDyingGasp,
    FiberDropCutOutside,
    TdLteBadPlacement,
    TdLteSectorCongestion,
    Mtu1500Fragmentation,
    CgnatRemoteAccessMismatch,
    PortReleaseSlaDelay,
    UnstableCopperNoisyForFastPath,
    VoipSipAlgOneWayAudio,
    VoipAuth403OrTimeout408,
    MokhaberatMdfJumperFault,
    RegionalZabbixOutage { problem_id: String },
    TicInternationalTransitLoss,
    PtPAlignmentOrNv2Mismatch,
    BgpPeerMisconfigOrDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallerMood {
    Calm,
    Impatient,
    Angry,
    Panicked,
    Skeptical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EvidenceTag {
    VerifiedIdentity,
    DirectMainJackAttempted,
    PortResetAttempted,
    LineMetricsInspected,
    IbsngInspected,
    Tr069PingRun,
    MtrRun,
    ZabbixOutageChecked,
    LandlineDialtoneDead,
    OpticalMetricsChecked,
    SipChecked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TicketCategory {
    PhysicalLine,
    AuthPppoe,
    SpeedPing,
    BillingFup,
    VoipSip,
    PortRelease195,
    OutageNoc,
    EnterpriseBgpPtP,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RootCauseCode {
    AuthCredentialsOrLock,
    BillingOrFupThrottle,
    CustomerInternalWiring,
    CustomerCpeOrWifiConfig,
    CustomerPowerOutage,
    ExternalFiberCut,
    MokhaberatLineOrMdf,
    Landline20117Fault,
    TdLteCoverageOrSector,
    MtuOrDnsRouting,
    CgnatLimitation,
    PortReleaseSla,
    VoipSipOrAlg,
    RegionalZabbixOutage,
    TicUpstreamLoss,
    EnterprisePtPOrBgp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Disposition {
    SolvedRemotely,
    ResolvedIbsng,
    ResolvedProfileOrReset,
    GuidedCpeConfig,
    LinkMasterZabbixIncident,
    EscalateMokhaberatMdf,
    DispatchFieldTech,
    ReferLandline20117,
    EscalateTier2,
    TransferSalesOrBilling,
    ProcessPortRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakKind {
    Tea,
    Restroom,
    Coaching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CtiState {
    Ready,
    Ringing,
    Talking,
    Hold,
    AcwWrapUp,
    Break(BreakKind),
    ShiftEnded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DelayedConsequenceKind {
    FastPathCallback,
    BouncedMokhaberatTicket,
    QaIdentityAuditFlag,
    Cra195Inquiry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelayedConsequence {
    pub trigger_on_shift: u32,
    pub kind: DelayedConsequenceKind,
    pub subscriber_name: String,
    pub summary: String,
    pub qa_delta: i32,
    pub credibility_delta: i32,
    pub nerves_delta: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subscriber {
    pub subscriber_id: u32,
    pub owner_name: String,
    pub national_id_last4: String,
    pub shahkar_verified: bool,
    pub registered_mobile: String,
    pub service_line: String,
    pub city_region: String,
    pub service_tech: ServiceTech,
    pub plan_name: String,
    pub status: AccountStatus,
    pub intl_gb_left: f32,
    pub dom_gb_left: f32,
    pub days_left: u16,
    pub topology: AccessTopology,
    pub prior_tickets: Vec<String>,
    pub has_active_195_warning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueOption {
    pub id: String,
    pub label: String,
    pub required_skill: Option<(Skill, u8)>,
    pub action_effect: DialogueEffect,
    pub customer_reply: String,
    pub patience_delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DialogueEffect {
    VerifyIdentity,
    AskLedsAndDialtone,
    CoachDirectMainJack,
    CoachWifiVsLanAndVpn,
    CoachReseatFiberPatch,
    CoachDisableSipAlg,
    CoachSetMtu1492,
    CoachRepositionTdLte,
    DeescalateMood,
    ExplainCgnatStaticIp,
    Confirm24hPortRelease,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveCall {
    pub call_id: String,
    pub dnis: String,
    pub caller_id: String,
    pub caller_id_matched: bool,
    pub identity_verified: bool,
    pub mood: CallerMood,
    pub patience: i32,
    pub talk_secs: u64,
    pub hold_secs: u64,
    pub acw_secs: u64,
    pub transcript: Vec<String>,
    pub available_options: Vec<DialogueOption>,
    pub used_options: BTreeSet<String>,
    pub subscriber: Subscriber,
    pub ibsng: IbsngState,
    pub nms: AccessNmsState,
    pub tr069: Tr069State,
    pub cpe: CpeLocalState,
    pub truth: GroundTruthFault,
    pub evidence: BTreeSet<EvidenceTag>,
    pub remote_fix_applied: bool,
    pub linked_zabbix_id: Option<String>,
    pub auth_violation_recorded: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ActionError {
    #[error("Action not allowed while CTI state is {0:?}")]
    InvalidCtiTransition(CtiState),
    #[error("Caller identity not verified — press [V] to verify Owner + National ID first")]
    CallerUnverified,
    #[error("Requires rank {0:?} or higher")]
    InsufficientRank(Rank),
    #[error("Missing required escalation evidence: {0}")]
    MissingEscalationEvidence(String),
    #[error("Action not applicable to current access line: {0}")]
    ActionNotApplicable(String),
    #[error("Incomplete ACW wrap-up: {0}")]
    InvalidAcwSubmission(String),
    #[error("Unknown or restricted command: {0}")]
    UnknownCommand(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimEvent {
    CallRinging(String),
    CallAnswered(String),
    IdentityVerified,
    DialogueLine(String),
    TelemetryUpdated(String),
    CliOutput(String),
    ZabbixAlert(String),
    CallResolved {
        summary: String,
        xp_gained: u32,
        qa_delta: i32,
        csat: f32,
    },
    Promoted(Rank),
    ShiftFinished,
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test sim::models::tests::rank_promotion_thresholds_enforce_xp_qa_and_fcr`
Expected: PASS (1 passed).

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml src/lib.rs src/sim/mod.rs src/sim/models.rs
git commit -m "feat(sim): add core Sabanet domain models and career rank gates"
```

---

### Task 2: CTI State Machine, Caller Auth & Escalation Gate Guards

**Files:**
- Create: `src/sim/state_machine.rs`
- Modify: `src/sim/mod.rs`

**Interfaces:**
- Consumes: `sim::models::{ActionError, ActiveCall, BreakKind, CtiState, Disposition, EvidenceTag, Rank, RootCauseCode, TicketCategory}`
- Produces: `pub struct AcwSubmission { pub category: TicketCategory, pub root_cause: RootCauseCode, pub disposition: Disposition, pub linked_zabbix_id: Option<String>, pub note: String }`, `pub fn transition_cti(current: CtiState, trigger: CtiTrigger, shift_expired: bool) -> Result<CtiState, ActionError>`, `pub fn require_rank(actual: Rank, required: Rank) -> Result<(), ActionError>`, `pub fn require_verified_for_sensitive(call: &mut ActiveCall, strict_qa: bool) -> Result<bool, ActionError>`, `pub fn validate_acw_submission(call: &ActiveCall, acw: &AcwSubmission) -> Result<(), ActionError>`.

- [ ] **Step 1: Write the failing test in `src/sim/state_machine.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn sample_call() -> ActiveCall {
        ActiveCall {
            call_id: "CALL-1".into(),
            dnis: "1524-Tech".into(),
            caller_id: "09120001122".into(),
            caller_id_matched: false,
            identity_verified: false,
            mood: CallerMood::Impatient,
            patience: 75,
            talk_secs: 45,
            hold_secs: 0,
            acw_secs: 10,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 1001,
                owner_name: "Reza Karimi".into(),
                national_id_last4: "4821".into(),
                shahkar_verified: true,
                registered_mobile: "09129998877".into(),
                service_line: "02188442211".into(),
                city_region: "Tehran-Sohrevardi".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL2+ 16Mbps 150GB".into(),
                status: AccountStatus::Active,
                intl_gb_left: 42.5,
                dom_gb_left: 90.0,
                days_left: 14,
                topology: AccessTopology::Copper {
                    center: "Shahid Beheshti".into(),
                    mdf: "MDF-02".into(),
                    cabinet: "K-14".into(),
                    pair: "118".into(),
                    dslam_port: "0/1/4".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 1001,
                username: "02188442211".into(),
                group: "ADSL_16M".into(),
                remaining_gb: 42.5,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: None,
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5-Annex A".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 12288,
                ds_max_kbps: 16400,
                us_rate_kbps: 1024,
                ds_snr_db: 6.2,
                us_snr_db: 8.5,
                ds_att_db: 32.0,
                us_att_db: 18.0,
                fec: 1400,
                crc: 95,
                es: 18,
                ses: 4,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 3,
                uptime_secs: 600,
                firmware: "1.0.4".into(),
                external_ip: "100.64.5.12".into(),
                connected_hosts: 4,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW8961N,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1492,
                sip_alg_enabled: true,
                wifi_24ghz_only: true,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth: GroundTruthFault::MokhaberatMdfJumperFault,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn cti_defers_shift_end_until_active_call_completes_acw() {
        let s = transition_cti(CtiState::Talking, CtiTrigger::ShiftClockExpired, true).unwrap();
        assert_eq!(s, CtiState::Talking);
        let s = transition_cti(s, CtiTrigger::Hangup, true).unwrap();
        assert_eq!(s, CtiState::AcwWrapUp);
        let s = transition_cti(s, CtiTrigger::SubmitAcw, true).unwrap();
        assert_eq!(s, CtiState::ShiftEnded);
    }

    #[test]
    fn mokhaberat_escalation_rejects_missing_main_jack_and_port_reset() {
        let mut call = sample_call();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::EscalateMokhaberatMdf,
            linked_zabbix_id: None,
            note: "Line drops".into(),
        };
        let err = validate_acw_submission(&call, &acw).unwrap_err();
        assert!(matches!(err, ActionError::MissingEscalationEvidence(_)));

        call.evidence.insert(EvidenceTag::DirectMainJackAttempted);
        call.evidence.insert(EvidenceTag::PortResetAttempted);
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        assert!(validate_acw_submission(&call, &acw).is_ok());
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test sim::state_machine::tests`
Expected: FAIL because `state_machine` module does not exist yet.

- [ ] **Step 3: Implement `src/sim/state_machine.rs` and export in `src/sim/mod.rs`**

Add `pub mod state_machine;` to `src/sim/mod.rs`, and create `src/sim/state_machine.rs`:
```rust
use crate::sim::models::{
    AccessNmsState, ActionError, ActiveCall, BreakKind, CtiState, Disposition, EvidenceTag, Rank,
    RootCauseCode, TicketCategory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtiTrigger {
    InboundRing,
    Answer,
    ToggleHold,
    Hangup,
    Transfer,
    SubmitAcw,
    TakeBreak(BreakKind),
    EndBreak,
    ShiftClockExpired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcwSubmission {
    pub category: TicketCategory,
    pub root_cause: RootCauseCode,
    pub disposition: Disposition,
    pub linked_zabbix_id: Option<String>,
    pub note: String,
}

pub fn transition_cti(
    current: CtiState,
    trigger: CtiTrigger,
    shift_expired: bool,
) -> Result<CtiState, ActionError> {
    match (current, trigger) {
        (CtiState::Ready, CtiTrigger::InboundRing) => Ok(CtiState::Ringing),
        (CtiState::Ringing, CtiTrigger::Answer) => Ok(CtiState::Talking),
        (CtiState::Talking, CtiTrigger::ToggleHold) => Ok(CtiState::Hold),
        (CtiState::Hold, CtiTrigger::ToggleHold) => Ok(CtiState::Talking),
        (CtiState::Talking | CtiState::Hold, CtiTrigger::Hangup | CtiTrigger::Transfer) => {
            Ok(CtiState::AcwWrapUp)
        }
        (CtiState::AcwWrapUp, CtiTrigger::SubmitAcw) => {
            if shift_expired {
                Ok(CtiState::ShiftEnded)
            } else {
                Ok(CtiState::Ready)
            }
        }
        (CtiState::Ready, CtiTrigger::TakeBreak(kind)) => Ok(CtiState::Break(kind)),
        (CtiState::Break(_), CtiTrigger::EndBreak) => {
            if shift_expired {
                Ok(CtiState::ShiftEnded)
            } else {
                Ok(CtiState::Ready)
            }
        }
        (CtiState::Ready | CtiState::Break(_) | CtiState::Ringing, CtiTrigger::ShiftClockExpired) => {
            Ok(CtiState::ShiftEnded)
        }
        (CtiState::Talking | CtiState::Hold | CtiState::AcwWrapUp, CtiTrigger::ShiftClockExpired) => {
            Ok(current)
        }
        _ => Err(ActionError::InvalidCtiTransition(current)),
    }
}

pub fn require_rank(actual: Rank, required: Rank) -> Result<(), ActionError> {
    if actual >= required {
        Ok(())
    } else {
        Err(ActionError::InsufficientRank(required))
    }
}

pub fn require_verified_for_sensitive(
    call: &mut ActiveCall,
    block_action: bool,
) -> Result<(), ActionError> {
    if call.identity_verified {
        return Ok(());
    }
    if block_action {
        Err(ActionError::CallerUnverified)
    } else {
        call.auth_violation_recorded = true;
        Ok(())
    }
}

pub fn validate_acw_submission(
    call: &ActiveCall,
    acw: &AcwSubmission,
) -> Result<(), ActionError> {
    if acw.note.trim().is_empty() {
        return Err(ActionError::InvalidAcwSubmission(
            "Work note cannot be empty".into(),
        ));
    }

    match acw.disposition {
        Disposition::EscalateMokhaberatMdf => {
            if !matches!(call.nms, AccessNmsState::Copper { .. }) {
                return Err(ActionError::ActionNotApplicable(
                    "Mokhaberat MDF escalation only applies to copper DSL lines".into(),
                ));
            }
            let missing: Vec<&str> = [
                (
                    EvidenceTag::DirectMainJackAttempted,
                    "Direct Main-Jack Test",
                ),
                (EvidenceTag::PortResetAttempted, "DSLAM Port Reset"),
                (
                    EvidenceTag::LineMetricsInspected,
                    "SNR/Attenuation Metrics",
                ),
            ]
            .into_iter()
            .filter_map(|(tag, label)| (!call.evidence.contains(&tag)).then_some(label))
            .collect();
            if !missing.is_empty() {
                return Err(ActionError::MissingEscalationEvidence(missing.join(", ")));
            }
        }
        Disposition::DispatchFieldTech => {
            let has_evidence = call.evidence.contains(&EvidenceTag::OpticalMetricsChecked)
                || call.evidence.contains(&EvidenceTag::LineMetricsInspected);
            if !has_evidence {
                return Err(ActionError::MissingEscalationEvidence(
                    "Optical/Physical telemetry must be inspected before Field Dispatch".into(),
                ));
            }
        }
        Disposition::LinkMasterZabbixIncident => {
            if acw.linked_zabbix_id.is_none() && call.linked_zabbix_id.is_none() {
                return Err(ActionError::MissingEscalationEvidence(
                    "Select an active Zabbix problem before linking incident".into(),
                ));
            }
        }
        _ => {}
    }

    Ok(())
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test sim::state_machine::tests`
Expected: PASS (2 passed).

- [ ] **Step 5: Commit**

```bash
git add src/sim/mod.rs src/sim/state_machine.rs
git commit -m "feat(sim): implement CTI state machine, auth gates, and escalation rules"
```

---

### Task 3: Live Diagnostic Mutations & Terminal CLI Simulator

**Files:**
- Create: `src/sim/diagnostics.rs`
- Modify: `src/sim/mod.rs`

**Interfaces:**
- Consumes: `sim::models::*`, `sim::state_machine::{require_rank, require_verified_for_sensitive}`
- Produces: `pub fn apply_coaching_effect(call: &mut ActiveCall, effect: DialogueEffect, stats: &AgentStats) -> String`, `pub fn ibsng_kill_session(call: &mut ActiveCall) -> Result<String, ActionError>`, `pub fn ibsng_clear_ghost_lock(call: &mut ActiveCall) -> Result<String, ActionError>`, `pub fn ibsng_clear_mac_bind(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError>`, `pub fn nms_port_reset(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError>`, `pub fn nms_switch_profile(call: &mut ActiveCall, rank: Rank, profile: DslProfile) -> Result<String, ActionError>`, `pub fn tr069_ping_diagnostic(call: &mut ActiveCall, rank: Rank, zabbix: &[ZabbixProblem]) -> Result<String, ActionError>`, `pub fn tr069_reboot(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError>`, `pub fn format_huawei_nms(nms: &AccessNmsState, topology: &AccessTopology) -> Vec<String>`, `pub fn run_cli_command(rank: Rank, tech_stat: u8, call: Option<&ActiveCall>, zabbix: &[ZabbixProblem], raw_cmd: &str) -> Result<Vec<String>, ActionError>`.

- [ ] **Step 1: Write the failing test in `src/sim/diagnostics.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn test_call_with_fault(truth: GroundTruthFault) -> ActiveCall {
        ActiveCall {
            call_id: "C-10".into(),
            dnis: "1524-Tech".into(),
            caller_id: "02188112233".into(),
            caller_id_matched: true,
            identity_verified: true,
            mood: CallerMood::Calm,
            patience: 80,
            talk_secs: 20,
            hold_secs: 0,
            acw_secs: 0,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 22,
                owner_name: "Sara Ahmadi".into(),
                national_id_last4: "1234".into(),
                shahkar_verified: true,
                registered_mobile: "09121112233".into(),
                service_line: "02188112233".into(),
                city_region: "Pardis".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL2+ 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 50.0,
                dom_gb_left: 80.0,
                days_left: 20,
                topology: AccessTopology::Copper {
                    center: "Pardis-01".into(),
                    mdf: "MDF-1".into(),
                    cabinet: "K-3".into(),
                    pair: "44".into(),
                    dslam_port: "0/2/1".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 22,
                username: "02188112233".into(),
                group: "ADSL_16M".into(),
                remaining_gb: 50.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: Some(IbsngSession {
                    session_id: "S-9".into(),
                    username: "02188112233".into(),
                    remote_ip: "100.64.1.9".into(),
                    nas_ip: "172.16.4.12".into(),
                    login_time: "09:10:00".into(),
                    duration_secs: 5000,
                    is_ghost_lock: true,
                    in_mb: 120,
                    out_mb: 880,
                }),
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5-Annex A".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 8192,
                ds_max_kbps: 14000,
                us_rate_kbps: 1024,
                ds_snr_db: 5.5,
                us_snr_db: 7.0,
                ds_att_db: 26.0,
                us_att_db: 14.0,
                fec: 2400,
                crc: 310,
                es: 45,
                ses: 9,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 2,
                uptime_secs: 1200,
                firmware: "1.0".into(),
                external_ip: "100.64.1.9".into(),
                connected_hosts: 2,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW9970,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1500,
                sip_alg_enabled: true,
                wifi_24ghz_only: false,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn direct_main_jack_improves_snr_when_home_splitter_is_faulty() {
        let mut call = test_call_with_fault(GroundTruthFault::HomeSplitterOrPosNoise);
        let stats = AgentStats {
            tech: 3,
            empathy: 4,
            bureaucracy: 2,
        };
        let _msg = apply_coaching_effect(&mut call, DialogueEffect::CoachDirectMainJack, &stats);
        assert!(call.cpe.main_jack_tested);
        assert!(call.evidence.contains(&EvidenceTag::DirectMainJackAttempted));
        if let AccessNmsState::Copper { ds_snr_db, crc, .. } = call.nms {
            assert!(ds_snr_db >= 14.0);
            assert_eq!(crc, 0);
        } else {
            panic!("expected copper NMS");
        }
    }

    #[test]
    fn mtr_distinguishes_intermediate_icmp_rate_limit_from_real_tic_loss() {
        let healthy = test_call_with_fault(GroundTruthFault::Wifi24GhzOrVpnBottleneck);
        let lines = run_cli_command(Rank::Tier2, 4, Some(&healthy), &[], "mtr --report 8.8.8.8")
            .unwrap();
        let joined = lines.join("\n");
        assert!(joined.contains("35.0%"));
        assert!(joined.contains("8.8.8.8") && joined.contains("0.0%"));

        let tic = test_call_with_fault(GroundTruthFault::TicInternationalTransitLoss);
        let tic_lines =
            run_cli_command(Rank::Tier2, 4, Some(&tic), &[], "mtr --report 8.8.8.8").unwrap();
        let tic_joined = tic_lines.join("\n");
        assert!(tic_joined.contains("8.8.8.8") && tic_joined.contains("24.0%"));
    }

    #[test]
    fn mtu_probe_flags_df_fragmentation_at_1500_when_mismatch_active() {
        let call = test_call_with_fault(GroundTruthFault::Mtu1500Fragmentation);
        let lines =
            run_cli_command(Rank::Tier1, 3, Some(&call), &[], "mtu-probe 4.2.2.4").unwrap();
        assert!(lines.join("\n").contains("Packet needs to be fragmented"));
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test sim::diagnostics::tests`
Expected: FAIL because `diagnostics` module does not exist yet.

- [ ] **Step 3: Implement `src/sim/diagnostics.rs` and export in `src/sim/mod.rs`**

Add `pub mod diagnostics;` to `src/sim/mod.rs`, and create `src/sim/diagnostics.rs`:
```rust
use crate::sim::models::{
    AccessNmsState, AccessTopology, ActionError, ActiveCall, AgentStats, DialogueEffect, DslProfile,
    EvidenceTag, GroundTruthFault, OntDownCause, Rank, ZabbixProblem,
};
use crate::sim::state_machine::{require_rank, require_verified_for_sensitive};

pub fn apply_coaching_effect(
    call: &mut ActiveCall,
    effect: DialogueEffect,
    stats: &AgentStats,
) -> String {
    match effect {
        DialogueEffect::VerifyIdentity => {
            call.identity_verified = true;
            call.evidence.insert(EvidenceTag::VerifiedIdentity);
            format!(
                "Identity verified: Owner {}, National ID *{}, Line {}.",
                call.subscriber.owner_name,
                call.subscriber.national_id_last4,
                call.subscriber.service_line
            )
        }
        DialogueEffect::AskLedsAndDialtone => {
            if call.truth == GroundTruthFault::DeadLandline20117 {
                call.evidence.insert(EvidenceTag::LandlineDialtoneDead);
                "Caller confirms: No landline dialtone at all, DSL LED is completely off.".into()
            } else {
                "Caller describes modem LEDs based on current line state.".into()
            }
        }
        DialogueEffect::CoachDirectMainJack => {
            call.evidence.insert(EvidenceTag::DirectMainJackAttempted);
            if stats.empathy < 2 && call.patience < 45 {
                return "Caller snapped: 'I don't have time to crawl behind the desk!' (Try calming them first)".into();
            }
            call.cpe.main_jack_tested = true;
            call.cpe.splitter_bypassed = true;
            if call.truth == GroundTruthFault::HomeSplitterOrPosNoise {
                if let AccessNmsState::Copper {
                    ds_snr_db,
                    us_snr_db,
                    crc,
                    ds_rate_kbps,
                    ..
                } = &mut call.nms
                {
                    *ds_snr_db = 15.2;
                    *us_snr_db = 14.1;
                    *crc = 0;
                    *ds_rate_kbps = (*ds_rate_kbps).max(16380);
                }
                call.remote_fix_applied = true;
                "Caller unplugged POS/cordless splitter and plugged direct into main jack — DSL SNR jumped cleanly!".into()
            } else {
                "Caller connected direct to main jack; line stats remained unchanged.".into()
            }
        }
        DialogueEffect::CoachWifiVsLanAndVpn => {
            call.cpe.wifi_24ghz_only = false;
            call.cpe.vpn_active = false;
            if call.truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck {
                call.remote_fix_applied = true;
                "Caller switched off VPN and tested via Cat6 LAN — speed jumped to full plan rate!".into()
            } else {
                "Caller tested over LAN with VPN off; symptom persists.".into()
            }
        }
        DialogueEffect::CoachReseatFiberPatch => {
            call.cpe.fiber_cord_reseated = true;
            if call.truth == GroundTruthFault::FiberPatchCordLooseOrBent {
                if let AccessNmsState::Fiber {
                    run_online,
                    last_down_cause,
                    ont_rx_dbm,
                    olt_rx_dbm,
                    ..
                } = &mut call.nms
                {
                    *run_online = true;
                    *last_down_cause = OntDownCause::None;
                    *ont_rx_dbm = -19.4;
                    *olt_rx_dbm = -20.1;
                }
                call.remote_fix_applied = true;
                "Caller un-kinked the SC/APC yellow patch cord and clicked it into the ONT — PON went solid green!".into()
            } else {
                "Caller reseated the optical patch cord; LOS/alarm status did not clear.".into()
            }
        }
        DialogueEffect::CoachDisableSipAlg => {
            if call.cpe.model == crate::sim::models::CpeModel::TpLinkW8961N {
                "TP-Link TD-W8961N legacy Web UI lacks a SIP ALG toggle — needs Telnet workaround or compatible router.".into()
            } else {
                call.cpe.sip_alg_enabled = false;
                if call.truth == GroundTruthFault::VoipSipAlgOneWayAudio {
                    call.remote_fix_applied = true;
                }
                "Caller unchecked SIP ALG under Advanced > NAT Forwarding > ALG and saved.".into()
            }
        }
        DialogueEffect::CoachSetMtu1492 => {
            call.cpe.mtu = 1492;
            if call.truth == GroundTruthFault::Mtu1500Fragmentation {
                call.remote_fix_applied = true;
                "Caller changed WAN PPPoE MTU from 1500 to 1492 and rebooted — blocked HTTPS sites now load!".into()
            } else {
                "Caller set MTU to 1492; issue unchanged.".into()
            }
        }
        DialogueEffect::CoachRepositionTdLte => {
            call.cpe.modem_repositioned = true;
            if call.truth == GroundTruthFault::TdLteBadPlacement {
                if let AccessNmsState::TdLte {
                    rsrp_dbm,
                    rsrq_db,
                    sinr_db,
                    ..
                } = &mut call.nms
                {
                    *rsrp_dbm = -84;
                    *rsrq_db = -9;
                    *sinr_db = 16;
                }
                call.remote_fix_applied = true;
                "Caller moved the TD-LTE CPE next to the upper window — RSRP improved to -84 dBm, SINR to 16 dB!".into()
            } else {
                "Caller moved modem near window; sector remains congested.".into()
            }
        }
        DialogueEffect::DeescalateMood => {
            call.mood = crate::sim::models::CallerMood::Calm;
            call.patience = (call.patience + 20).min(100);
            "Caller calmed down after clear empathy and acknowledgment.".into()
        }
        DialogueEffect::ExplainCgnatStaticIp => {
            if call.truth == GroundTruthFault::CgnatRemoteAccessMismatch {
                call.remote_fix_applied = true;
            }
            "Explained residential CGNAT sharing vs Static IP add-on for CCTV/remote access.".into()
        }
        DialogueEffect::Confirm24hPortRelease => {
            if call.truth == GroundTruthFault::PortReleaseSlaDelay {
                call.remote_fix_applied = true;
            }
            "Verified Port Release ticket SLA (24 business hours) and escalated urgent Mokhaberat release.".into()
        }
    }
}

pub fn ibsng_kill_session(call: &mut ActiveCall) -> Result<String, ActionError> {
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    let Some(session) = &call.ibsng.active_session else {
        return Err(ActionError::ActionNotApplicable(
            "No active IBSng session to kill".into(),
        ));
    };
    if session.is_ghost_lock {
        return Ok("NAS did not respond to Disconnect-Request (stale Ghost Lock still present in IBSng DB — use Clear!).".into());
    }
    call.ibsng.active_session = None;
    Ok("Sent RADIUS Disconnect-Request to NAS; active session terminated.".into())
}

pub fn ibsng_clear_ghost_lock(call: &mut ActiveCall) -> Result<String, ActionError> {
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    let Some(session) = &call.ibsng.active_session else {
        return Err(ActionError::ActionNotApplicable(
            "No session lock in IBSng to clear".into(),
        ));
    };
    let was_ghost = session.is_ghost_lock;
    call.ibsng.active_session = None;
    if was_ghost && call.truth == GroundTruthFault::GhostSessionLock {
        call.remote_fix_applied = true;
        Ok("Cleared Ghost Online lock from IBSng DB — subscriber CPE authenticated cleanly via PPPoE!".into())
    } else {
        Ok("Cleared IBSng session entry.".into())
    }
}

pub fn ibsng_clear_mac_bind(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier2)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    if call.ibsng.mac_bound.take().is_some() {
        Ok("Cleared Limit MAC Address binding in IBSng User Info.".into())
    } else {
        Err(ActionError::ActionNotApplicable(
            "No MAC binding configured on account".into(),
        ))
    }
}

pub fn nms_port_reset(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::PortResetAttempted);
    match &mut call.nms {
        AccessNmsState::Copper { oper_up, .. } => {
            *oper_up = true;
            Ok("Executed Huawei DSLAM port reset (`deactivate` / `activate`); line retrained.".into())
        }
        AccessNmsState::Fiber { .. } => {
            Ok("Executed OLT `ont reset` on GPON port.".into())
        }
        AccessNmsState::TdLte { .. } => Ok("Triggered TD-LTE sector CPE re-attach.".into()),
        AccessNmsState::PtP { .. } => Err(ActionError::ActionNotApplicable(
            "Use PtP channel/NV2 tuning for radio links".into(),
        )),
    }
}

pub fn nms_switch_profile(
    call: &mut ActiveCall,
    rank: Rank,
    profile: DslProfile,
) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier2)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::LineMetricsInspected);
    match &mut call.nms {
        AccessNmsState::Copper {
            channel_mode,
            ds_snr_db,
            ds_rate_kbps,
            ..
        } => {
            *channel_mode = profile;
            match profile {
                DslProfile::FastPath => {
                    *ds_snr_db = (*ds_snr_db - 1.5).max(3.0);
                    if call.truth == GroundTruthFault::UnstableCopperNoisyForFastPath {
                        // Feels fixed right now if SNR was borderline, handled in resolution ripple
                        call.remote_fix_applied = *ds_snr_db >= 9.0;
                    }
                    Ok("Switched line profile to Fast Path (low-latency, reduced error correction).".into())
                }
                DslProfile::Interleaved | DslProfile::StableCap => {
                    *ds_snr_db += 3.2;
                    *ds_rate_kbps = (*ds_rate_kbps).min(12288);
                    if call.truth == GroundTruthFault::UnstableCopperNoisyForFastPath {
                        call.remote_fix_applied = true;
                    }
                    Ok("Switched line profile to Interleaved/Stable Cap — SNR margin increased.".into())
                }
                _ => Ok(format!("Applied DSLAM profile {:?}.", profile)),
            }
        }
        _ => Err(ActionError::ActionNotApplicable(
            "DSL line profiles apply only to copper ADSL/VDSL ports".into(),
        )),
    }
}

pub fn tr069_ping_diagnostic(
    call: &mut ActiveCall,
    rank: Rank,
    zabbix: &[ZabbixProblem],
) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    call.evidence.insert(EvidenceTag::Tr069PingRun);
    if call.tr069.external_ip == "0.0.0.0" {
        call.tr069.last_ping_loss_pct = Some(100);
        call.tr069.last_ping_avg_ms = None;
        return Ok("TR-069 IPPingDiagnostics failed: WANPPPConnection has IP 0.0.0.0.".into());
    }
    let outage = matches!(
        call.truth,
        GroundTruthFault::TicInternationalTransitLoss | GroundTruthFault::RegionalZabbixOutage { .. }
    ) || zabbix
        .iter()
        .any(|z| z.matches_region.as_deref() == Some(&call.subscriber.city_region));
    if outage {
        call.tr069.last_ping_loss_pct = Some(25);
        call.tr069.last_ping_avg_ms = Some(148);
        Ok("TR-069 IPPingDiagnostics (8.8.8.8): 25% loss, avg 148ms (upstream degradation).".into())
    } else {
        call.tr069.last_ping_loss_pct = Some(0);
        call.tr069.last_ping_avg_ms = Some(24);
        Ok("TR-069 IPPingDiagnostics (8.8.8.8): 0% loss, avg 24ms (WAN link healthy!).".into())
    }
}

pub fn tr069_reboot(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    call.tr069.last_inform_mins_ago = 0;
    call.tr069.uptime_secs = 15;
    Ok("Pushed GenieACS `Reboot` RPC to CPE; device came back online.".into())
}

pub fn format_huawei_nms(nms: &AccessNmsState, topology: &AccessTopology) -> Vec<String> {
    match (nms, topology) {
        (
            AccessNmsState::Copper {
                oper_up,
                standard,
                channel_mode,
                g_inp,
                sra,
                ds_rate_kbps,
                ds_max_kbps,
                us_rate_kbps,
                ds_snr_db,
                us_snr_db,
                ds_att_db,
                us_att_db,
                fec,
                crc,
                es,
                ses,
                uas,
            },
            AccessTopology::Copper {
                center, dslam_port, ..
            },
        ) => vec![
            format!("MA5600T({center})# display line operation {dslam_port}"),
            format!("Port Oper State                 : {}", if *oper_up { "Showtime (Up)" } else { "Down / Handshaking" }),
            format!("Channel mode                    : {channel_mode:?}"),
            format!("Standard in port training       : {standard}"),
            format!("G.INP / SRA                     : {} / {}", if *g_inp { "Enable" } else { "Disable" }, if *sra { "Enable" } else { "Disable" }),
            format!("Downstream actual / max (Kbps)  : {ds_rate_kbps} / {ds_max_kbps}"),
            format!("Upstream actual rate (Kbps)     : {us_rate_kbps}"),
            format!("Downstream / Upstream SNR (dB)  : {ds_snr_db:.1} / {us_snr_db:.1}"),
            format!("Downstream / Upstream Att (dB)  : {ds_att_db:.1} / {us_att_db:.1}"),
            format!("Counters (FEC/CRC/ES/SES/UAS)   : {fec} / {crc} / {es} / {ses} / {uas}"),
        ],
        (
            AccessNmsState::Fiber {
                control_active,
                run_online,
                match_state,
                distance_m,
                last_down_cause,
                ont_rx_dbm,
                tx_dbm,
                olt_rx_dbm,
                temp_c,
                voltage_v,
                bias_ma,
            },
            AccessTopology::Fiber {
                olt_host,
                fsp,
                ont_id,
                ont_sn,
            },
        ) => vec![
            format!("{olt_host}(config-if-gpon)# display ont info {fsp} {ont_id}"),
            format!("Control flag / Run state        : {} / {}", if *control_active { "active" } else { "deactivated" }, if *run_online { "online" } else { "offline" }),
            format!("Match state / ONT distance(m)   : {} / {distance_m}m", if *match_state { "match" } else { "mismatch" }),
            format!("SN                              : {ont_sn}"),
            format!("Last down cause                 : {last_down_cause:?}"),
            format!("ONT Rx / Tx / OLT Rx (dBm)      : {ont_rx_dbm:.2} / {tx_dbm:.2} / {olt_rx_dbm:.2}"),
            format!("Temp / Voltage / Bias           : {temp_c}C / {voltage_v:.3}V / {bias_ma}mA"),
        ],
        (
            AccessNmsState::TdLte {
                cell_id,
                band,
                rsrp_dbm,
                rsrq_db,
                sinr_db,
                sector_load_pct,
            },
            _,
        ) => vec![
            format!("TD-LTE Sector Telemetry | CELL_ID: {cell_id} | Band: {band}"),
            format!("RSRP: {rsrp_dbm} dBm | RSRQ: {rsrq_db} dB | SINR: {sinr_db} dB"),
            format!("Sector Load: {sector_load_pct}%"),
        ],
        (
            AccessNmsState::PtP {
                ch0_dbm,
                ch1_dbm,
                noise_floor_dbm,
                ccq_tx_pct,
                ccq_rx_pct,
                nv2_cell_radius_km,
                actual_distance_km,
            },
            AccessTopology::EnterprisePtP { pop_site, link_id },
        ) => vec![
            format!("MikroTik PtP [{pop_site} :: {link_id}]"),
            format!("Signal Ch0/Ch1: {ch0_dbm} / {ch1_dbm} dBm | Noise Floor: {noise_floor_dbm} dBm"),
            format!("CCQ Tx/Rx: {ccq_tx_pct}% / {ccq_rx_pct}% | NV2 Cell Radius: {nv2_cell_radius_km}km (True: {actual_distance_km}km)"),
        ],
        _ => vec!["No matching NMS view for topology.".into()],
    }
}

pub fn run_cli_command(
    rank: Rank,
    tech_stat: u8,
    call: Option<&ActiveCall>,
    zabbix: &[ZabbixProblem],
    raw_cmd: &str,
) -> Result<Vec<String>, ActionError> {
    let parts: Vec<&str> = raw_cmd.split_whitespace().collect();
    let Some((&cmd, args)) = parts.split_first() else {
        return Ok(vec![]);
    };

    match cmd {
        "help" => Ok(vec![
            "Available: help, clear, ping <host>, nslookup <domain>".into(),
            "Rank 2+: mtu-probe <host> | Rank 3+: mtr --report <host>, sip-check, mikrotik ... | Rank 4: bgp summary".into(),
        ]),
        "ping" => {
            let target = args.first().copied().unwrap_or("8.8.8.8");
            let tic_loss = call.is_some_and(|c| c.truth == GroundTruthFault::TicInternationalTransitLoss)
                && !target.ends_with(".ir");
            if tic_loss {
                Ok(vec![
                    format!("PING {target}: 56 data bytes — 25% packet loss, avg 172.4 ms (TIC intl degradation)"),
                ])
            } else if call.is_some_and(|c| {
                matches!(
                    c.truth,
                    GroundTruthFault::GhostSessionLock
                        | GroundTruthFault::FiberDropCutOutside
                        | GroundTruthFault::FiberCustomerPowerOutageDyingGasp
                )
            }) {
                Ok(vec![format!("PING {target}: 100% packet loss (CPE unreachable)")])
            } else {
                Ok(vec![format!("PING {target}: 0% packet loss, avg 23.1 ms")])
            }
        }
        "nslookup" => {
            let domain = args.first().copied().unwrap_or("sabanet.ir");
            Ok(vec![
                "Server:  dns1.sabanet.ir (AS39501)".into(),
                format!("Name:    {domain}"),
                "Address: 185.143.232.10".into(),
            ])
        }
        "mtu-probe" => {
            require_rank(rank, Rank::Tier1)?;
            let target = args.first().copied().unwrap_or("4.2.2.4");
            let mtu_fail = call.is_some_and(|c| {
                c.truth == GroundTruthFault::Mtu1500Fragmentation && c.cpe.mtu > 1492
            });
            if mtu_fail {
                Ok(vec![
                    format!("Pinging {target} with 1472 bytes of data (DF=1):"),
                    "Packet needs to be fragmented but DF set.".into(),
                    "Tip: Lower PPPoE MTU from 1500 to 1492 (or 1480).".into(),
                ])
            } else {
                Ok(vec![
                    format!("Pinging {target} with 1464 bytes of data (DF=1): Reply in 21ms — MTU 1492 clean."),
                ])
            }
        }
        "mtr" => {
            require_rank(rank, Rank::Tier2)?;
            let target = args.last().copied().unwrap_or("8.8.8.8");
            let real_tic_loss = call.is_some_and(|c| {
                c.truth == GroundTruthFault::TicInternationalTransitLoss && !target.ends_with(".ir")
            }) || zabbix.iter().any(|z| z.host.contains("TIC"));
            let final_loss = if real_tic_loss { "24.0%" } else { "0.0%" };
            let final_avg = if real_tic_loss { "168.4" } else { "23.0" };
            let mut out = vec![
                format!("HOST: ops-node.sabanet.ir    Loss%   Snt   Last   Avg   Best   Wrst   StDev"),
                "  1.|-- 192.168.1.1          0.0%   100    0.8   0.9    0.6    2.1     0.2".into(),
                "  2.|-- bras-teh01.saba      0.0%   100    6.5   7.1    5.8   14.2     1.1".into(),
                "  3.|-- core-ix.as39501     35.0%   100   14.2  15.0   12.1   28.4     2.0".into(),
                format!("  4.|-- tic-transit.ir       {final_loss:>5}  100   45.6  52.1   40.2  202.1    29.1"),
                format!("  5.|-- {target:<20} {final_loss:>5}  100   22.4 {final_avg:>5}   21.5  188.1    14.8"),
            ];
            if tech_stat >= 4 && !real_tic_loss {
                out.push("[Tech>=4 Hint] Hop 3 35% loss is core ICMP rate-limiting (Hop 5 is 0.0% — link is clean).".into());
            }
            Ok(out)
        }
        "sip-check" | "asterisk" => {
            require_rank(rank, Rank::Tier2)?;
            let Some(c) = call else {
                return Ok(vec!["No active subscriber context.".into()]);
            };
            if c.truth == GroundTruthFault::VoipSipAlgOneWayAudio && c.cpe.sip_alg_enabled {
                Ok(vec![
                    "asterisk -rx 'sip show peers': Sabafon/Sabatel Registered, RTP media mismatch (SIP ALG rewriting private Contact header -> One-Way Audio)".into(),
                ])
            } else if c.truth == GroundTruthFault::VoipAuth403OrTimeout408 {
                Ok(vec![
                    "asterisk -rx 'sip show peers': UNREACHABLE / 408 Request Timeout (UDP 5060 blocked or Fail2ban jail triggered)".into(),
                ])
            } else {
                Ok(vec!["SIP Trunk / Sabafon Peer: OK (32 ms), RTP symmetric.".into()])
            }
        }
        "mikrotik" => {
            require_rank(rank, Rank::Tier2)?;
            if raw_cmd.contains("ppp") {
                if let Some(c) = call {
                    if let Some(s) = &c.ibsng.active_session {
                        return Ok(vec![format!(
                            "/ppp active print: name={} service=pppoe address={} uptime={}s (ghost_lock={})",
                            s.username, s.remote_ip, s.duration_secs, s.is_ghost_lock
                        )]);
                    }
                }
                Ok(vec!["/ppp active print: 0 matching active sessions on BRAS.".into()])
            } else {
                Ok(vec![
                    "/log print where message~\"radius\": radius authentication check completed".into(),
                ])
            }
        }
        "bgp" => {
            require_rank(rank, Rank::NocEnterprise)?;
            let bgp_bad = call.is_some_and(|c| c.truth == GroundTruthFault::BgpPeerMisconfigOrDown);
            if bgp_bad {
                Ok(vec![
                    "display bgp peer (AS39501): Neighbor 198.51.100.2 AS65010 State=Active (TCP 179 handshake failing)".into(),
                ])
            } else {
                Ok(vec![
                    "display bgp peer (AS39501): Neighbor 185.143.232.1 AS12880 State=Established PfxRcd=4120".into(),
                ])
            }
        }
        _ => Err(ActionError::UnknownCommand(raw_cmd.into())),
    }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test sim::diagnostics::tests`
Expected: PASS (3 passed).

- [ ] **Step 5: Commit**

```bash
git add src/sim/mod.rs src/sim/diagnostics.rs
git commit -m "feat(sim): add live coaching mutations, NMS/IBSng actions, and CLI diagnostics"
```

---

### Task 4: Resolution Grading, KPIs, RPG XP & Delayed Consequences

**Files:**
- Create: `src/sim/resolution.rs`
- Modify: `src/sim/mod.rs`

**Interfaces:**
- Consumes: `sim::models::*`, `sim::state_machine::{AcwSubmission, validate_acw_submission}`
- Produces: `pub struct ResolutionOutcome { pub fcr: bool, pub csat: f32, pub qa_delta: i32, pub xp_gained: u32, pub nerves_delta: i32, pub credibility_delta: i32, pub summary: String, pub delayed: Option<DelayedConsequence> }`, `pub fn evaluate_resolution(call: &ActiveCall, acw: &AcwSubmission, profile: &mut AgentProfile, kpis: &mut ShiftKpis) -> Result<ResolutionOutcome, ActionError>`, `pub fn spend_skill_point(profile: &mut AgentProfile, skill: Skill) -> Result<(), ActionError>`.

- [ ] **Step 1: Write the failing test in `src/sim/resolution.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn call_for_resolution(truth: GroundTruthFault) -> ActiveCall {
        ActiveCall {
            call_id: "R-1".into(),
            dnis: "1524-Tech".into(),
            caller_id: "09120001111".into(),
            caller_id_matched: true,
            identity_verified: true,
            mood: CallerMood::Calm,
            patience: 85,
            talk_secs: 90,
            hold_secs: 10,
            acw_secs: 20,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 50,
                owner_name: "Ali".into(),
                national_id_last4: "9999".into(),
                shahkar_verified: true,
                registered_mobile: "09120001111".into(),
                service_line: "02144001122".into(),
                city_region: "Tehran".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 20.0,
                dom_gb_left: 50.0,
                days_left: 10,
                topology: AccessTopology::Copper {
                    center: "C1".into(),
                    mdf: "M1".into(),
                    cabinet: "K1".into(),
                    pair: "12".into(),
                    dslam_port: "0/0/1".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 50,
                username: "02144001122".into(),
                group: "ADSL".into(),
                remaining_gb: 20.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: None,
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5".into(),
                channel_mode: DslProfile::FastPath,
                g_inp: false,
                sra: false,
                ds_rate_kbps: 16000,
                ds_max_kbps: 17000,
                us_rate_kbps: 1024,
                ds_snr_db: 7.1,
                us_snr_db: 8.0,
                ds_att_db: 38.0,
                us_att_db: 21.0,
                fec: 500,
                crc: 40,
                es: 5,
                ses: 1,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 1,
                uptime_secs: 500,
                firmware: "1.0".into(),
                external_ip: "100.64.0.1".into(),
                connected_hosts: 1,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW8961N,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1492,
                sip_alg_enabled: false,
                wifi_24ghz_only: false,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn fast_path_on_noisy_copper_line_triggers_delayed_callback() {
        let call = call_for_resolution(GroundTruthFault::UnstableCopperNoisyForFastPath);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::SpeedPing,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::ResolvedProfileOrReset,
            linked_zabbix_id: None,
            note: "Forced Fast Path for gamer".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(out.delayed.is_some());
        assert_eq!(out.delayed.unwrap().kind, DelayedConsequenceKind::FastPathCallback);
    }

    #[test]
    fn dead_landline_misrouted_to_field_tech_penalizes_credibility() {
        let mut call = call_for_resolution(GroundTruthFault::DeadLandline20117);
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::ExternalFiberCut,
            disposition: Disposition::DispatchFieldTech,
            linked_zabbix_id: None,
            note: "Sent field tech".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(!out.fcr);
        assert!(out.credibility_delta < 0);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test sim::resolution::tests`
Expected: FAIL because `resolution` module does not exist yet.

- [ ] **Step 3: Implement `src/sim/resolution.rs` and export in `src/sim/mod.rs`**

Add `pub mod resolution;` to `src/sim/mod.rs`, and create `src/sim/resolution.rs`:
```rust
use crate::sim::models::{
    AccessNmsState, ActionError, ActiveCall, AgentProfile, Cra195Risk, DelayedConsequence,
    DelayedConsequenceKind, Disposition, DslProfile, GroundTruthFault, RootCauseCode, ShiftKpis,
    Skill,
};
use crate::sim::state_machine::{AcwSubmission, validate_acw_submission};

#[derive(Debug, Clone, PartialEq)]
pub struct ResolutionOutcome {
    pub fcr: bool,
    pub csat: f32,
    pub qa_delta: i32,
    pub xp_gained: u32,
    pub nerves_delta: i32,
    pub credibility_delta: i32,
    pub summary: String,
    pub delayed: Option<DelayedConsequence>,
}

pub fn expected_solution(truth: &GroundTruthFault) -> (RootCauseCode, Disposition) {
    match truth {
        GroundTruthFault::WrongPppoePassword => {
            (RootCauseCode::AuthCredentialsOrLock, Disposition::SolvedRemotely)
        }
        GroundTruthFault::GhostSessionLock => {
            (RootCauseCode::AuthCredentialsOrLock, Disposition::ResolvedIbsng)
        }
        GroundTruthFault::QuotaExhaustedWalledGarden => {
            (RootCauseCode::BillingOrFupThrottle, Disposition::TransferSalesOrBilling)
        }
        GroundTruthFault::HomeSplitterOrPosNoise => {
            (RootCauseCode::CustomerInternalWiring, Disposition::SolvedRemotely)
        }
        GroundTruthFault::DeadLandline20117 => {
            (RootCauseCode::Landline20117Fault, Disposition::ReferLandline20117)
        }
        GroundTruthFault::Wifi24GhzOrVpnBottleneck => {
            (RootCauseCode::CustomerCpeOrWifiConfig, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::FiberPatchCordLooseOrBent => {
            (RootCauseCode::CustomerInternalWiring, Disposition::SolvedRemotely)
        }
        GroundTruthFault::FiberCustomerPowerOutageDyingGasp => {
            (RootCauseCode::CustomerPowerOutage, Disposition::SolvedRemotely)
        }
        GroundTruthFault::FiberDropCutOutside => {
            (RootCauseCode::ExternalFiberCut, Disposition::DispatchFieldTech)
        }
        GroundTruthFault::TdLteBadPlacement => {
            (RootCauseCode::TdLteCoverageOrSector, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::TdLteSectorCongestion => {
            (RootCauseCode::TdLteCoverageOrSector, Disposition::EscalateTier2)
        }
        GroundTruthFault::Mtu1500Fragmentation => {
            (RootCauseCode::MtuOrDnsRouting, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::CgnatRemoteAccessMismatch => {
            (RootCauseCode::CgnatLimitation, Disposition::TransferSalesOrBilling)
        }
        GroundTruthFault::PortReleaseSlaDelay => {
            (RootCauseCode::PortReleaseSla, Disposition::ProcessPortRelease)
        }
        GroundTruthFault::UnstableCopperNoisyForFastPath => {
            (RootCauseCode::MokhaberatLineOrMdf, Disposition::ResolvedProfileOrReset)
        }
        GroundTruthFault::VoipSipAlgOneWayAudio => {
            (RootCauseCode::VoipSipOrAlg, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::VoipAuth403OrTimeout408 => {
            (RootCauseCode::VoipSipOrAlg, Disposition::EscalateTier2)
        }
        GroundTruthFault::MokhaberatMdfJumperFault => {
            (RootCauseCode::MokhaberatLineOrMdf, Disposition::EscalateMokhaberatMdf)
        }
        GroundTruthFault::RegionalZabbixOutage { .. } => {
            (RootCauseCode::RegionalZabbixOutage, Disposition::LinkMasterZabbixIncident)
        }
        GroundTruthFault::TicInternationalTransitLoss => {
            (RootCauseCode::TicUpstreamLoss, Disposition::EscalateTier2)
        }
        GroundTruthFault::PtPAlignmentOrNv2Mismatch => {
            (RootCauseCode::EnterprisePtPOrBgp, Disposition::DispatchFieldTech)
        }
        GroundTruthFault::BgpPeerMisconfigOrDown => {
            (RootCauseCode::EnterprisePtPOrBgp, Disposition::EscalateTier2)
        }
    }
}

pub fn evaluate_resolution(
    call: &ActiveCall,
    acw: &AcwSubmission,
    profile: &mut AgentProfile,
    kpis: &mut ShiftKpis,
) -> Result<ResolutionOutcome, ActionError> {
    validate_acw_submission(call, acw)?;

    let (expected_cause, expected_disp) = expected_solution(&call.truth);
    let cause_ok = acw.root_cause == expected_cause;
    let disp_ok = acw.disposition == expected_disp;
    let remote_needed = matches!(
        call.truth,
        GroundTruthFault::GhostSessionLock
            | GroundTruthFault::HomeSplitterOrPosNoise
            | GroundTruthFault::Wifi24GhzOrVpnBottleneck
            | GroundTruthFault::FiberPatchCordLooseOrBent
            | GroundTruthFault::Mtu1500Fragmentation
            | GroundTruthFault::TdLteBadPlacement
    );
    let remote_done = !remote_needed || call.remote_fix_applied;
    let fcr = cause_ok && disp_ok && remote_done;

    let mut qa_delta = if fcr { 2 } else { -8 };
    let mut credibility_delta = 0;
    let mut nerves_delta = if fcr { 2 } else { -8 };
    let mut delayed: Option<DelayedConsequence> = None;

    if call.auth_violation_recorded {
        qa_delta -= 12;
        delayed = Some(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::QaIdentityAuditFlag,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary: "QA Audit flagged unverified sensitive action on prior call.".into(),
            qa_delta: -15,
            credibility_delta: 0,
            nerves_delta: -5,
        });
    }

    if let AccessNmsState::Copper {
        channel_mode: DslProfile::FastPath,
        ds_snr_db,
        ..
    } = call.nms
    {
        if ds_snr_db < 9.0 && acw.disposition == Disposition::ResolvedProfileOrReset {
            delayed = Some(DelayedConsequence {
                trigger_on_shift: profile.shift_number + 2,
                kind: DelayedConsequenceKind::FastPathCallback,
                subscriber_name: call.subscriber.owner_name.clone(),
                summary: "Gamer called back furious after 30+ drops/day from Fast Path on 7 dB SNR line.".into(),
                qa_delta: -15,
                credibility_delta: 0,
                nerves_delta: -12,
            });
        }
    }

    if !fcr && matches!(acw.disposition, Disposition::EscalateMokhaberatMdf | Disposition::DispatchFieldTech) {
        credibility_delta -= 12;
        delayed = Some(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::BouncedMokhaberatTicket,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary: "Field/Mokhaberat bounced ticket back: fault was actually customer-side or 20117.".into(),
            qa_delta: -10,
            credibility_delta: -10,
            nerves_delta: -8,
        });
    } else if fcr && matches!(acw.disposition, Disposition::EscalateMokhaberatMdf | Disposition::DispatchFieldTech) {
        credibility_delta += 5;
    }

    if call.truth == GroundTruthFault::PortReleaseSlaDelay && !fcr {
        profile.cra_195_risk = match profile.cra_195_risk {
            Cra195Risk::Low => Cra195Risk::Elevated,
            _ => Cra195Risk::Audit,
        };
        delayed = Some(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::Cra195Inquiry,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary: "CRA 195 complaint filed over delayed 24h Port Release.".into(),
            qa_delta: -18,
            credibility_delta: 0,
            nerves_delta: -15,
        });
    }

    let csat = if fcr {
        (3.5 + (call.patience as f32 / 100.0) * 1.5).min(5.0)
    } else {
        (1.5 + (call.patience as f32 / 100.0) * 1.5).min(3.2)
    };

    let xp_gained = if fcr {
        50 + (profile.rank as u32) * 15
    } else if cause_ok || disp_ok {
        20
    } else {
        10
    };

    profile.xp += xp_gained;
    profile.nerves = (profile.nerves + nerves_delta).clamp(0, 100);
    profile.mokhaberat_credibility =
        (profile.mokhaberat_credibility + credibility_delta).clamp(0, 100);

    kpis.calls_handled += 1;
    kpis.total_handle_secs += call.talk_secs + call.hold_secs + call.acw_secs;
    if fcr {
        kpis.fcr_count += 1;
    }
    kpis.qa_score = (kpis.qa_score + qa_delta).clamp(0, 100);
    kpis.csat_sum += csat;
    kpis.csat_count += 1;

    let summary = if fcr {
        format!("Clean FCR ({expected_disp:?}) | +{xp_gained} XP | CSAT {csat:.1}")
    } else {
        format!(
            "Missed root cause/disposition (expected {expected_cause:?} -> {expected_disp:?}) | +{xp_gained} XP | CSAT {csat:.1}"
        )
    };

    Ok(ResolutionOutcome {
        fcr,
        csat,
        qa_delta,
        xp_gained,
        nerves_delta,
        credibility_delta,
        summary,
        delayed,
    })
}

pub fn spend_skill_point(profile: &mut AgentProfile, skill: Skill) -> Result<(), ActionError> {
    if profile.skill_points == 0 {
        return Err(ActionError::ActionNotApplicable(
            "No unspent skill points available".into(),
        ));
    }
    let stat = match skill {
        Skill::Tech => &mut profile.stats.tech,
        Skill::Empathy => &mut profile.stats.empathy,
        Skill::Bureaucracy => &mut profile.stats.bureaucracy,
    };
    if *stat >= 10 {
        return Err(ActionError::ActionNotApplicable(
            "Skill is already at maximum level 10".into(),
        ));
    }
    *stat += 1;
    profile.skill_points -= 1;
    Ok(())
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test sim::resolution::tests`
Expected: PASS (2 passed).

- [ ] **Step 5: Commit**

```bash
git add src/sim/mod.rs src/sim/resolution.rs
git commit -m "feat(sim): add ACW grading, KPI math, XP progression, and delayed consequences"
```

---

### Task 5: Shift Engine, Dialogue Skill Checks & Zabbix Outage Coordinator

**Files:**
- Create: `src/sim/shift.rs`
- Modify: `src/sim/mod.rs`

**Interfaces:**
- Consumes: `sim::models::*`, `sim::state_machine::*`, `sim::diagnostics::*`, `sim::resolution::*`
- Produces: `pub enum SimAction`, `pub struct ShiftState`, `pub struct ShiftEngine` with `ShiftEngine::new(profile: AgentProfile, queue: Vec<ActiveCall>, zabbix: Vec<ZabbixProblem>, pending_consequences: Vec<DelayedConsequence>) -> Self`, `apply(&mut self, action: SimAction) -> Result<Vec<SimEvent>, ActionError>`, `start_next_shift(&mut self, queue: Vec<ActiveCall>, zabbix: Vec<ZabbixProblem>)`.

- [ ] **Step 1: Write the failing test in `src/sim/shift.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn make_simple_call(id: &str) -> ActiveCall {
        ActiveCall {
            call_id: id.into(),
            dnis: "1524-Tech".into(),
            caller_id: "09121234567".into(),
            caller_id_matched: true,
            identity_verified: false,
            mood: CallerMood::Angry,
            patience: 70,
            talk_secs: 0,
            hold_secs: 0,
            acw_secs: 0,
            transcript: vec!["Caller: Internet died!".into()],
            available_options: vec![DialogueOption {
                id: "verify".into(),
                label: "[Verify] Confirm owner & national ID".into(),
                required_skill: None,
                action_effect: DialogueEffect::VerifyIdentity,
                customer_reply: "Yes, I'm Reza Karimi, ending in 4821.".into(),
                patience_delta: 0,
            }],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 10,
                owner_name: "Reza Karimi".into(),
                national_id_last4: "4821".into(),
                shahkar_verified: true,
                registered_mobile: "09121234567".into(),
                service_line: "02188001122".into(),
                city_region: "Tehran".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 10.0,
                dom_gb_left: 50.0,
                days_left: 5,
                topology: AccessTopology::Copper {
                    center: "C1".into(),
                    mdf: "M1".into(),
                    cabinet: "K1".into(),
                    pair: "1".into(),
                    dslam_port: "0/1/0".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 10,
                username: "02188001122".into(),
                group: "ADSL".into(),
                remaining_gb: 10.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: Some(IbsngSession {
                    session_id: "S1".into(),
                    username: "02188001122".into(),
                    remote_ip: "100.64.1.2".into(),
                    nas_ip: "172.16.4.1".into(),
                    login_time: "08:00:00".into(),
                    duration_secs: 300,
                    is_ghost_lock: true,
                    in_mb: 10,
                    out_mb: 20,
                }),
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 16380,
                ds_max_kbps: 20000,
                us_rate_kbps: 1024,
                ds_snr_db: 14.0,
                us_snr_db: 12.0,
                ds_att_db: 22.0,
                us_att_db: 12.0,
                fec: 10,
                crc: 0,
                es: 0,
                ses: 0,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 1,
                uptime_secs: 100,
                firmware: "1.0".into(),
                external_ip: "0.0.0.0".into(),
                connected_hosts: 1,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW8961N,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1492,
                sip_alg_enabled: false,
                wifi_24ghz_only: false,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth: GroundTruthFault::GhostSessionLock,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn engine_runs_full_call_cycle_from_ring_to_resolution() {
        let mut engine = ShiftEngine::new(
            AgentProfile::new(),
            vec![make_simple_call("CALL-1")],
            vec![],
            vec![],
        );
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::Ringing);
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::SelectDialogue(0)).unwrap();
        engine.apply(SimAction::IbsngClearGhostLock).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        let evs = engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::AuthPppoe,
                root_cause: RootCauseCode::AuthCredentialsOrLock,
                disposition: Disposition::ResolvedIbsng,
                linked_zabbix_id: None,
                note: "Cleared stale ghost session in IBSng".into(),
            }))
            .unwrap();
        assert!(evs.iter().any(|e| matches!(e, SimEvent::CallResolved { .. })));
        assert_eq!(engine.kpis.fcr_count, 1);
        assert_eq!(engine.cti, CtiState::ShiftEnded);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test sim::shift::tests`
Expected: FAIL because `shift` module does not exist yet.

- [ ] **Step 3: Implement `src/sim/shift.rs` and update `src/sim/mod.rs`**

Create `src/sim/shift.rs`:
```rust
use crate::sim::diagnostics::{
    apply_coaching_effect, ibsng_clear_ghost_lock, ibsng_clear_mac_bind, ibsng_kill_session,
    nms_port_reset, nms_switch_profile, run_cli_command, tr069_ping_diagnostic, tr069_reboot,
};
use crate::sim::models::{
    ActionError, ActiveCall, AgentProfile, BreakKind, CtiState, DelayedConsequence, DslProfile,
    EvidenceTag, ShiftKpis, SimEvent, Skill, ZabbixProblem,
};
use crate::sim::resolution::{evaluate_resolution, spend_skill_point};
use crate::sim::state_machine::{AcwSubmission, CtiTrigger, transition_cti};
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub enum SimAction {
    Tick { paused: bool },
    Answer,
    ToggleHold,
    Hangup,
    Transfer,
    TakeBreak(BreakKind),
    EndBreak,
    SelectDialogue(usize),
    InspectLineMetrics,
    InspectOpticalMetrics,
    IbsngKillSession,
    IbsngClearGhostLock,
    IbsngClearMacBind,
    NmsPortReset,
    NmsSwitchProfile(DslProfile),
    Tr069Ping,
    Tr069Reboot,
    AckZabbix(String),
    LinkZabbixIncident(String),
    RunCli(String),
    SubmitAcw(AcwSubmission),
    SpendSkillPoint(Skill),
}

#[derive(Debug, Clone)]
pub struct ShiftEngine {
    pub profile: AgentProfile,
    pub kpis: ShiftKpis,
    pub cti: CtiState,
    pub shift_elapsed_secs: u64,
    pub shift_duration_secs: u64,
    pub queue: VecDeque<ActiveCall>,
    pub active_call: Option<ActiveCall>,
    pub zabbix: Vec<ZabbixProblem>,
    pub pending_consequences: Vec<DelayedConsequence>,
    pub shift_notices: Vec<String>,
    pub last_cli_output: Vec<String>,
}

impl ShiftEngine {
    pub fn new(
        mut profile: AgentProfile,
        queue: Vec<ActiveCall>,
        zabbix: Vec<ZabbixProblem>,
        mut pending_consequences: Vec<DelayedConsequence>,
    ) -> Self {
        let mut notices = Vec::new();
        let mut kpis = ShiftKpis::default();
        let mut remaining = Vec::new();

        for item in pending_consequences.drain(..) {
            if item.trigger_on_shift <= profile.shift_number {
                kpis.qa_score = (kpis.qa_score + item.qa_delta).clamp(0, 100);
                profile.mokhaberat_credibility =
                    (profile.mokhaberat_credibility + item.credibility_delta).clamp(0, 100);
                profile.nerves = (profile.nerves + item.nerves_delta).clamp(0, 100);
                notices.push(format!("[Ripple: {}] {}", item.subscriber_name, item.summary));
            } else {
                remaining.push(item);
            }
        }

        Self {
            profile,
            kpis,
            cti: CtiState::Ready,
            shift_elapsed_secs: 0,
            shift_duration_secs: 720,
            queue: VecDeque::from(queue),
            active_call: None,
            zabbix,
            pending_consequences: remaining,
            shift_notices: notices,
            last_cli_output: vec!["Sabanet Ops Diagnostic Shell ready. Type `help`.".into()],
        }
    }

    pub fn start_next_shift(
        &mut self,
        queue: Vec<ActiveCall>,
        zabbix: Vec<ZabbixProblem>,
    ) {
        self.profile.shift_number += 1;
        self.profile.nerves = (self.profile.nerves + 35).min(100);
        let next = Self::new(
            self.profile.clone(),
            queue,
            zabbix,
            self.pending_consequences.clone(),
        );
        *self = next;
    }

    fn shift_expired(&self) -> bool {
        self.shift_elapsed_secs >= self.shift_duration_secs
            || (self.queue.is_empty() && self.active_call.is_none())
            || self.profile.nerves <= 0
    }

    pub fn apply(&mut self, action: SimAction) -> Result<Vec<SimEvent>, ActionError> {
        let mut events = Vec::new();
        match action {
            SimAction::Tick { paused } => {
                if paused || self.cti == CtiState::ShiftEnded {
                    return Ok(events);
                }
                self.shift_elapsed_secs += 1;
                for z in &mut self.zabbix {
                    if self.shift_elapsed_secs % 60 == 0 {
                        z.duration_mins += 1;
                    }
                }
                if let Some(call) = &mut self.active_call {
                    match self.cti {
                        CtiState::Talking => {
                            call.talk_secs += 1;
                            if call.talk_secs % 8 == 0 && call.patience > 0 {
                                let drain = if self.profile.stats.empathy >= 4 { 1 } else { 2 };
                                call.patience = (call.patience - drain).max(0);
                            }
                        }
                        CtiState::Hold => {
                            call.hold_secs += 1;
                        }
                        CtiState::AcwWrapUp => {
                            call.acw_secs += 1;
                        }
                        _ => {}
                    }
                } else if self.cti == CtiState::Ready {
                    if let Some(next_call) = self.queue.pop_front() {
                        let cid = next_call.call_id.clone();
                        self.active_call = Some(next_call);
                        self.cti = transition_cti(self.cti, CtiTrigger::InboundRing, false)?;
                        events.push(SimEvent::CallRinging(cid));
                    } else if self.shift_expired() {
                        self.cti = transition_cti(self.cti, CtiTrigger::ShiftClockExpired, true)?;
                        events.push(SimEvent::ShiftFinished);
                    }
                }
                if self.shift_elapsed_secs >= self.shift_duration_secs
                    && matches!(self.cti, CtiState::Ready | CtiState::Break(_))
                {
                    self.cti = transition_cti(self.cti, CtiTrigger::ShiftClockExpired, true)?;
                    events.push(SimEvent::ShiftFinished);
                }
            }
            SimAction::Answer => {
                self.cti = transition_cti(self.cti, CtiTrigger::Answer, self.shift_expired())?;
                if let Some(c) = &self.active_call {
                    events.push(SimEvent::CallAnswered(c.call_id.clone()));
                }
            }
            SimAction::ToggleHold => {
                self.cti = transition_cti(self.cti, CtiTrigger::ToggleHold, self.shift_expired())?;
            }
            SimAction::Hangup => {
                self.cti = transition_cti(self.cti, CtiTrigger::Hangup, self.shift_expired())?;
            }
            SimAction::Transfer => {
                self.cti = transition_cti(self.cti, CtiTrigger::Transfer, self.shift_expired())?;
            }
            SimAction::TakeBreak(kind) => {
                self.cti = transition_cti(self.cti, CtiTrigger::TakeBreak(kind), self.shift_expired())?;
                if kind == BreakKind::Tea {
                    self.profile.nerves = (self.profile.nerves + 25).min(100);
                    self.shift_elapsed_secs += 300;
                }
            }
            SimAction::EndBreak => {
                self.cti = transition_cti(self.cti, CtiTrigger::EndBreak, self.shift_expired())?;
            }
            SimAction::SelectDialogue(idx) => {
                if self.cti != CtiState::Talking {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let opt = call
                    .available_options
                    .get(idx)
                    .cloned()
                    .ok_or_else(|| ActionError::ActionNotApplicable("Invalid dialogue index".into()))?;
                if let Some((skill, min_lvl)) = opt.required_skill {
                    let actual = match skill {
                        Skill::Tech => self.profile.stats.tech,
                        Skill::Empathy => self.profile.stats.empathy,
                        Skill::Bureaucracy => self.profile.stats.bureaucracy,
                    };
                    if actual < min_lvl {
                        return Err(ActionError::ActionNotApplicable(format!(
                            "Requires {skill:?} level {min_lvl}"
                        )));
                    }
                }
                call.used_options.insert(opt.id.clone());
                call.transcript.push(format!("Agent: {}", opt.label));
                let effect_msg = apply_coaching_effect(call, opt.action_effect, &self.profile.stats);
                call.transcript.push(format!("Caller: {}", opt.customer_reply));
                call.transcript.push(format!("[System] {effect_msg}"));
                call.patience = (call.patience + opt.patience_delta).clamp(0, 100);
                if opt.action_effect == crate::sim::models::DialogueEffect::VerifyIdentity {
                    events.push(SimEvent::IdentityVerified);
                } else {
                    events.push(SimEvent::DialogueLine(effect_msg));
                }
            }
            SimAction::InspectLineMetrics => {
                if let Some(call) = &mut self.active_call {
                    call.evidence.insert(EvidenceTag::LineMetricsInspected);
                }
            }
            SimAction::InspectOpticalMetrics => {
                if let Some(call) = &mut self.active_call {
                    call.evidence.insert(EvidenceTag::OpticalMetricsChecked);
                }
            }
            SimAction::IbsngKillSession => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = ibsng_kill_session(call)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::IbsngClearGhostLock => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = ibsng_clear_ghost_lock(call)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::IbsngClearMacBind => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = ibsng_clear_mac_bind(call, self.profile.rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::NmsPortReset => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = nms_port_reset(call, self.profile.rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::NmsSwitchProfile(profile) => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = nms_switch_profile(call, self.profile.rank, profile)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::Tr069Ping => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = tr069_ping_diagnostic(call, self.profile.rank, &self.zabbix)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::Tr069Reboot => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let msg = tr069_reboot(call, self.profile.rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::AckZabbix(id) => {
                if let Some(p) = self.zabbix.iter_mut().find(|p| p.id == id) {
                    p.acked = true;
                    if let Some(c) = &mut self.active_call {
                        c.evidence.insert(EvidenceTag::ZabbixOutageChecked);
                    }
                    events.push(SimEvent::ZabbixAlert(format!("Acknowledged {id}")));
                }
            }
            SimAction::LinkZabbixIncident(id) => {
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                call.linked_zabbix_id = Some(id.clone());
                call.evidence.insert(EvidenceTag::ZabbixOutageChecked);
                events.push(SimEvent::ZabbixAlert(format!("Linked ticket to {id}")));
            }
            SimAction::RunCli(raw) => {
                if raw.trim() == "clear" {
                    self.last_cli_output.clear();
                    return Ok(events);
                }
                let out = run_cli_command(
                    self.profile.rank,
                    self.profile.stats.tech,
                    self.active_call.as_ref(),
                    &self.zabbix,
                    &raw,
                )?;
                if let Some(c) = &mut self.active_call {
                    if raw.starts_with("mtr") {
                        c.evidence.insert(EvidenceTag::MtrRun);
                    } else if raw.starts_with("sip") || raw.starts_with("asterisk") {
                        c.evidence.insert(EvidenceTag::SipChecked);
                    }
                }
                self.last_cli_output.push(format!("ops@sabanet:~$ {raw}"));
                self.last_cli_output.extend(out.clone());
                events.push(SimEvent::CliOutput(out.join("\n")));
            }
            SimAction::SubmitAcw(acw) => {
                if self.cti != CtiState::AcwWrapUp {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                let call = self
                    .active_call
                    .as_ref()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let outcome = evaluate_resolution(call, &acw, &mut self.profile, &mut self.kpis)?;
                if let Some(delayed) = outcome.delayed {
                    self.pending_consequences.push(delayed);
                }
                self.active_call = None;
                let expired = self.shift_expired();
                self.cti = transition_cti(self.cti, CtiTrigger::SubmitAcw, expired)?;
                events.push(SimEvent::CallResolved {
                    summary: outcome.summary,
                    xp_gained: outcome.xp_gained,
                    qa_delta: outcome.qa_delta,
                    csat: outcome.csat,
                });
                if self.cti == CtiState::ShiftEnded {
                    if let Some(next_rank) = self.profile.eligible_promotion(&self.kpis) {
                        self.profile.rank = next_rank;
                        self.profile.skill_points += 2;
                        events.push(SimEvent::Promoted(next_rank));
                    } else {
                        self.profile.skill_points += 1;
                    }
                    events.push(SimEvent::ShiftFinished);
                }
            }
            SimAction::SpendSkillPoint(skill) => {
                spend_skill_point(&mut self.profile, skill)?;
            }
        }
        Ok(events)
    }
}
```

Update `src/sim/mod.rs`:
```rust
pub mod diagnostics;
pub mod models;
pub mod resolution;
pub mod shift;
pub mod state_machine;

pub use shift::{ShiftEngine, SimAction};
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test sim::shift::tests`
Expected: PASS (1 passed).

- [ ] **Step 5: Commit**

```bash
git add src/sim/mod.rs src/sim/shift.rs
git commit -m "feat(sim): implement ShiftEngine loop, dialogue checks, and shift lifecycle"
```


---

### Task 6: Authored Sabanet TOML Scenarios & Seeded Procedural Generator

**Files:**
- Create: `assets/scenarios/rank1_trainee.toml`
- Create: `assets/scenarios/rank2_tier1.toml`
- Create: `assets/scenarios/rank3_tier2.toml`
- Create: `assets/scenarios/rank4_noc.toml`
- Create: `src/content/mod.rs`
- Create: `src/content/scenarios.rs`
- Create: `src/content/generator.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `sim::models::*`
- Produces: `pub mod content` exposing `pub fn build_shift_queue(rank: Rank, shift_number: u32, seed: u64, count: usize) -> (Vec<ActiveCall>, Vec<ZabbixProblem>)`, `pub fn load_embedded_packs() -> Result<Vec<ScenarioPack>, String>`.

- [ ] **Step 1: Add `pub mod content;` to `src/lib.rs` and write failing test in `src/content/mod.rs`**

Update `src/lib.rs`:
```rust
pub mod content;
pub mod sim;
```

Create `src/content/mod.rs`:
```rust
pub mod generator;
pub mod scenarios;

use crate::sim::models::{ActiveCall, Rank, ZabbixProblem};
use rand::{SeedableRng, rngs::StdRng};

pub fn build_shift_queue(
    rank: Rank,
    shift_number: u32,
    seed: u64,
    count: usize,
) -> (Vec<ActiveCall>, Vec<ZabbixProblem>) {
    let packs = scenarios::load_embedded_packs().expect("embedded TOML scenario packs must parse");
    let mut rng = StdRng::seed_from_u64(seed ^ ((shift_number as u64) << 16) ^ (rank as u64));
    generator::assemble_shift(&packs, rank, shift_number, count, &mut rng)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_packs_load_and_generate_deterministic_shift() {
        let packs = scenarios::load_embedded_packs().unwrap();
        assert_eq!(packs.len(), 4);

        let (q1, z1) = build_shift_queue(Rank::Trainee, 1, 42, 6);
        let (q2, z2) = build_shift_queue(Rank::Trainee, 1, 42, 6);
        assert_eq!(q1.len(), 6);
        assert_eq!(q1[0].subscriber.owner_name, q2[0].subscriber.owner_name);
        assert_eq!(z1.len(), z2.len());
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test content::tests`
Expected: FAIL because `scenarios`, `generator`, and TOML files do not exist yet.

- [ ] **Step 3: Create the 4 Sabanet TOML packs, `src/content/scenarios.rs`, and `src/content/generator.rs`**

Create `assets/scenarios/rank1_trainee.toml`:
```toml
rank = "Trainee"

[[cases]]
id = "r1_ghost_691"
dnis = "1524-Tech"
caller_id = "09123456789"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: Power blinked 10 minutes ago and now my internet light is red! My neighbor works fine!"
owner_name = "Bahram Moradi"
national_id_last4 = "3019"
mobile = "09123456789"
service_line = "02188776655"
city_region = "Tehran-Vanak"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps 120GB"
status = "Active"
intl_gb_left = 34.5
dom_gb_left = 80.0
days_left = 19
center = "Vanak"
mdf = "MDF-04"
cabinet = "K-12"
pair = "204"
dslam_port = "0/1/12"
truth = "GhostSessionLock"
cpe_model = "TpLinkW8961N"
ds_snr = 14.5
ds_att = 21.0
crc = 2
ghost_session = true
external_ip = "0.0.0.0"

[[cases]]
id = "r1_splitter_pos"
dnis = "1524-Tech"
caller_id = "09128881122"
caller_id_matched = false
mood = "Impatient"
opening_line = "Caller: Every time our cafe phone rings or someone pays with the card reader, internet dies!"
owner_name = "Narges Hoseini"
national_id_last4 = "7741"
mobile = "09127770011"
service_line = "02166554433"
city_region = "Tehran-Enghelab"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps Business"
status = "Active"
intl_gb_left = 88.0
dom_gb_left = 140.0
days_left = 25
center = "Enghelab"
mdf = "MDF-01"
cabinet = "K-07"
pair = "88"
dslam_port = "0/3/5"
truth = "HomeSplitterOrPosNoise"
cpe_model = "TpLinkW8961N"
ds_snr = 5.4
ds_att = 27.0
crc = 420
ghost_session = false
external_ip = "100.64.9.41"

[[cases]]
id = "r1_walled_garden"
dnis = "1524-Tech"
caller_id = "09351112233"
caller_id_matched = true
mood = "Calm"
opening_line = "Caller: My Wi-Fi shows connected with full bars, but every website redirects to ecare.sabanet.ir!"
owner_name = "Kianoush Tavakoli"
national_id_last4 = "5520"
mobile = "09351112233"
service_line = "03132221100"
city_region = "Isfahan-Chaharbagh"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 8Mbps 60GB"
status = "ExpiredWalledGarden"
intl_gb_left = 0.0
dom_gb_left = 0.0
days_left = 0
center = "Chaharbagh"
mdf = "MDF-02"
cabinet = "K-03"
pair = "19"
dslam_port = "0/0/9"
truth = "QuotaExhaustedWalledGarden"
cpe_model = "TpLinkW8961N"
ds_snr = 16.0
ds_att = 19.0
crc = 0
ghost_session = false
external_ip = "10.200.14.88"

[[cases]]
id = "r1_dead_20117"
dnis = "1524-Tech"
caller_id = "09124449988"
caller_id_matched = true
mood = "Panicked"
opening_line = "Caller: Everything on my ADSL modem went dark — DSL light won't even blink!"
owner_name = "Mehdi Rahimi"
national_id_last4 = "1108"
mobile = "09124449988"
service_line = "02177889900"
city_region = "Tehran-Narmak"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps 100GB"
status = "Active"
intl_gb_left = 61.0
dom_gb_left = 90.0
days_left = 16
center = "Narmak"
mdf = "MDF-05"
cabinet = "K-19"
pair = "312"
dslam_port = "0/2/14"
truth = "DeadLandline20117"
cpe_model = "TpLinkW8961N"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "0.0.0.0"
```

Create `assets/scenarios/rank2_tier1.toml`:
```toml
rank = "Tier1"

[[cases]]
id = "r2_fiber_dying_gasp"
dnis = "1524-Tech"
caller_id = "09125557766"
caller_id_matched = true
mood = "Impatient"
opening_line = "Caller: My SabaFiber went completely offline! Did your fiber cable break in Pardis?"
owner_name = "Shirin Azimi"
national_id_last4 = "6402"
mobile = "09125557766"
service_line = "02176290011"
city_region = "Pardis"
service_tech = "SabaFiber"
plan_name = "SabaFiber 300Mbps 500GB"
status = "Active"
intl_gb_left = 310.0
dom_gb_left = 500.0
days_left = 22
center = "OLT-Pardis-01"
mdf = "0/1/4"
cabinet = "12"
pair = "HWTC-9BDB1102"
dslam_port = "0/1/4"
truth = "FiberCustomerPowerOutageDyingGasp"
cpe_model = "HuaweiHg8245H"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "0.0.0.0"
ont_rx_dbm = -40.0
ont_down_cause = "DyingGasp"

[[cases]]
id = "r2_fiber_patch_bend"
dnis = "1524-Tech"
caller_id = "09126003344"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: We moved our TV stand and now a red LOS light is blinking on the SabaFiber box!"
owner_name = "Farhad Jafari"
national_id_last4 = "8890"
mobile = "09126003344"
service_line = "02144901234"
city_region = "Tehran-Punak"
service_tech = "SabaFiber"
plan_name = "SabaFiber 100Mbps 300GB"
status = "Active"
intl_gb_left = 180.0
dom_gb_left = 300.0
days_left = 18
center = "OLT-Punak-02"
mdf = "0/2/1"
cabinet = "7"
pair = "HWTC-7AA20014"
dslam_port = "0/2/1"
truth = "FiberPatchCordLooseOrBent"
cpe_model = "HuaweiHg8245H"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "0.0.0.0"
ont_rx_dbm = -32.4
ont_down_cause = "Losi"

[[cases]]
id = "r2_mtu_1500"
dnis = "1524-Tech"
caller_id = "09192223344"
caller_id_matched = true
mood = "Skeptical"
opening_line = "Caller: Google and Telegram work, but banking portals and half my HTTPS sites spin forever!"
owner_name = "Omid Safavi"
national_id_last4 = "2190"
mobile = "09192223344"
service_line = "02188220099"
city_region = "Tehran-Sohrevardi"
service_tech = "Vdsl2"
plan_name = "VDSL2 50Mbps 300GB"
status = "Active"
intl_gb_left = 205.0
dom_gb_left = 400.0
days_left = 21
center = "Sohrevardi"
mdf = "MDF-03"
cabinet = "K-09"
pair = "75"
dslam_port = "0/4/3"
truth = "Mtu1500Fragmentation"
cpe_model = "TpLinkW9970"
ds_snr = 15.8
ds_att = 14.0
crc = 1
ghost_session = false
external_ip = "100.64.22.18"
mtu = 1500

[[cases]]
id = "r2_port_release_195"
dnis = "1524-Tech"
caller_id = "09123338899"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: I requested port release in ecare 30 hours ago and my line is still locked! I'm opening a 195 complaint!"
owner_name = "Mina Rostami"
national_id_last4 = "9044"
mobile = "09123338899"
service_line = "02122334455"
city_region = "Tehran-SaadatAbad"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps 100GB"
status = "PortReleasePending"
intl_gb_left = 12.0
dom_gb_left = 40.0
days_left = 3
center = "SaadatAbad"
mdf = "MDF-01"
cabinet = "K-11"
pair = "55"
dslam_port = "0/1/9"
truth = "PortReleaseSlaDelay"
cpe_model = "TpLinkW8961N"
ds_snr = 13.2
ds_att = 23.0
crc = 0
ghost_session = false
external_ip = "100.64.11.4"
```

Create `assets/scenarios/rank3_tier2.toml`:
```toml
rank = "Tier2"

[[cases]]
id = "r3_gamer_fast_path"
dnis = "1524-Tech"
caller_id = "09365551234"
caller_id_matched = true
mood = "Impatient"
opening_line = "Caller: Put my port on Gaming Profile / Fast Path right now! My ping is 92ms!"
owner_name = "Peyman Alavi"
national_id_last4 = "4412"
mobile = "09365551234"
service_line = "02133445566"
city_region = "Tehran-Pirouzi"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps 200GB"
status = "Active"
intl_gb_left = 95.0
dom_gb_left = 180.0
days_left = 12
center = "Pirouzi"
mdf = "MDF-02"
cabinet = "K-22"
pair = "190"
dslam_port = "0/3/8"
truth = "UnstableCopperNoisyForFastPath"
cpe_model = "TpLinkW9970"
ds_snr = 7.4
ds_att = 44.0
crc = 180
ghost_session = false
external_ip = "100.64.7.19"

[[cases]]
id = "r3_sip_alg_oneway"
dnis = "1524-Enterprise"
caller_id = "02188990011"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: Our Sabafon/Sabatel office phones ring and connect, but customers cannot hear our voice!"
owner_name = "Samaneh Shirazi"
national_id_last4 = "7031"
mobile = "09127001122"
service_line = "02188990011"
city_region = "Tehran-Beheshti"
service_tech = "VoipSabatel"
plan_name = "Sabatel Business + VDSL2"
status = "Active"
intl_gb_left = 400.0
dom_gb_left = 700.0
days_left = 28
center = "Beheshti"
mdf = "MDF-01"
cabinet = "K-02"
pair = "14"
dslam_port = "0/0/4"
truth = "VoipSipAlgOneWayAudio"
cpe_model = "TpLinkW9970"
ds_snr = 18.0
ds_att = 12.0
crc = 0
ghost_session = false
external_ip = "185.143.234.44"
sip_alg_enabled = true

[[cases]]
id = "r3_mokhaberat_mdf"
dnis = "1524-Tech"
caller_id = "09129004455"
caller_id_matched = true
mood = "Skeptical"
opening_line = "Caller: I already plugged directly into the building main junction box and still get 50 drops a day!"
owner_name = "Hamidreza Nouri"
national_id_last4 = "6105"
mobile = "09129004455"
service_line = "02155667788"
city_region = "Tehran-ShahrRey"
service_tech = "Adsl2Plus"
plan_name = "ADSL2+ 16Mbps 150GB"
status = "Active"
intl_gb_left = 70.0
dom_gb_left = 120.0
days_left = 15
center = "ShahrRey"
mdf = "MDF-07"
cabinet = "K-31"
pair = "409"
dslam_port = "0/5/11"
truth = "MokhaberatMdfJumperFault"
cpe_model = "TpLinkW9970"
ds_snr = 5.1
ds_att = 56.5
crc = 980
ghost_session = false
external_ip = "100.64.50.3"
```

Create `assets/scenarios/rank4_noc.toml`:
```toml
rank = "NocEnterprise"

[[cases]]
id = "r4_pardis_excavation_outage"
dnis = "1524-Tech"
caller_id = "09121010101"
caller_id_matched = true
mood = "Panicked"
opening_line = "Caller: Our entire building in Pardis Phase 4 just got red LOS on SabaFiber!"
owner_name = "Babak Zandi"
national_id_last4 = "3321"
mobile = "09121010101"
service_line = "02176291100"
city_region = "Pardis"
service_tech = "SabaFiber"
plan_name = "SabaFiber 1000Mbps"
status = "Active"
intl_gb_left = 800.0
dom_gb_left = 1200.0
days_left = 26
center = "OLT-Pardis-01"
mdf = "0/1/2"
cabinet = "4"
pair = "HWTC-8821AA04"
dslam_port = "0/1/2"
truth = "RegionalZabbixOutage"
zabbix_problem_id = "ZBX-PARDIS-01"
cpe_model = "HuaweiHg8245H"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "0.0.0.0"
ont_rx_dbm = -40.0
ont_down_cause = "Los"

[[cases]]
id = "r4_tic_intl_loss"
dnis = "1524-Enterprise"
caller_id = "02188109000"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: Iranian banking/local sites load instantly, but our foreign APIs have 25% packet loss!"
owner_name = "Dara Kiani (CTO)"
national_id_last4 = "5501"
mobile = "09122020202"
service_line = "02188109000"
city_region = "Tehran-Arjantin"
service_tech = "DedicatedSla"
plan_name = "Dedicated Fiber SLA 200M"
status = "Active"
intl_gb_left = 999.0
dom_gb_left = 999.0
days_left = 30
center = "AS39501-POP-Teh"
mdf = "0/0/1"
cabinet = "1"
pair = "HWTC-CORP-90"
dslam_port = "0/0/1"
truth = "TicInternationalTransitLoss"
cpe_model = "HuaweiHg8245H"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "185.143.233.10"
ont_rx_dbm = -16.5
ont_down_cause = "None"

[[cases]]
id = "r4_bgp_active_loop"
dnis = "1524-Enterprise"
caller_id = "02144009090"
caller_id_matched = true
mood = "Angry"
opening_line = "Caller: Our dedicated /24 BGP prefix stopped announcing after a maintenance window!"
owner_name = "Arash Maleki (NetOps)"
national_id_last4 = "1984"
mobile = "09123030303"
service_line = "02144009090"
city_region = "Tehran-KarajSpecial"
service_tech = "DedicatedSla"
plan_name = "Dedicated BGP Transit"
status = "Active"
intl_gb_left = 999.0
dom_gb_left = 999.0
days_left = 30
center = "POP-West"
mdf = "Link-88"
cabinet = "0"
pair = "PtP-88"
dslam_port = "0/0/8"
truth = "BgpPeerMisconfigOrDown"
cpe_model = "HuaweiHg8245H"
ds_snr = 0.0
ds_att = 0.0
crc = 0
ghost_session = false
external_ip = "198.51.100.1"
```

Create `src/content/scenarios.rs`:
```rust
use crate::sim::models::{
    AccessNmsState, AccessTopology, AccountStatus, ActiveCall, CallerMood, CpeLocalState, CpeModel,
    DialogueEffect, DialogueOption, DslProfile, GroundTruthFault, IbsngLogEntry, IbsngSession,
    IbsngState, OntDownCause, Rank, ServiceTech, Skill, Subscriber, Tr069State,
};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Deserialize)]
pub struct ScenarioPack {
    pub rank: Rank,
    pub cases: Vec<CaseTemplate>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CaseTemplate {
    pub id: String,
    pub dnis: String,
    pub caller_id: String,
    pub caller_id_matched: bool,
    pub mood: CallerMood,
    pub opening_line: String,
    pub owner_name: String,
    pub national_id_last4: String,
    pub mobile: String,
    pub service_line: String,
    pub city_region: String,
    pub service_tech: ServiceTech,
    pub plan_name: String,
    pub status: String,
    pub intl_gb_left: f32,
    pub dom_gb_left: f32,
    pub days_left: u16,
    pub center: String,
    pub mdf: String,
    pub cabinet: String,
    pub pair: String,
    pub dslam_port: String,
    pub truth: String,
    pub zabbix_problem_id: Option<String>,
    pub cpe_model: CpeModel,
    pub ds_snr: f32,
    pub ds_att: f32,
    pub crc: u32,
    pub ghost_session: bool,
    pub external_ip: String,
    pub mtu: Option<u16>,
    pub sip_alg_enabled: Option<bool>,
    pub ont_rx_dbm: Option<f32>,
    pub ont_down_cause: Option<OntDownCause>,
}

fn parse_status(s: &str) -> AccountStatus {
    match s {
        "FupThrottled" => AccountStatus::FupThrottled,
        "ExpiredWalledGarden" => AccountStatus::ExpiredWalledGarden,
        "PortReleasePending" => AccountStatus::PortReleasePending { hours_elapsed: 30 },
        "RanjePending" => AccountStatus::RanjePending,
        _ => AccountStatus::Active,
    }
}

fn parse_truth(s: &str, zbx_id: Option<String>) -> GroundTruthFault {
    match s {
        "WrongPppoePassword" => GroundTruthFault::WrongPppoePassword,
        "GhostSessionLock" => GroundTruthFault::GhostSessionLock,
        "QuotaExhaustedWalledGarden" => GroundTruthFault::QuotaExhaustedWalledGarden,
        "HomeSplitterOrPosNoise" => GroundTruthFault::HomeSplitterOrPosNoise,
        "DeadLandline20117" => GroundTruthFault::DeadLandline20117,
        "Wifi24GhzOrVpnBottleneck" => GroundTruthFault::Wifi24GhzOrVpnBottleneck,
        "FiberPatchCordLooseOrBent" => GroundTruthFault::FiberPatchCordLooseOrBent,
        "FiberCustomerPowerOutageDyingGasp" => GroundTruthFault::FiberCustomerPowerOutageDyingGasp,
        "FiberDropCutOutside" => GroundTruthFault::FiberDropCutOutside,
        "TdLteBadPlacement" => GroundTruthFault::TdLteBadPlacement,
        "TdLteSectorCongestion" => GroundTruthFault::TdLteSectorCongestion,
        "Mtu1500Fragmentation" => GroundTruthFault::Mtu1500Fragmentation,
        "CgnatRemoteAccessMismatch" => GroundTruthFault::CgnatRemoteAccessMismatch,
        "PortReleaseSlaDelay" => GroundTruthFault::PortReleaseSlaDelay,
        "UnstableCopperNoisyForFastPath" => GroundTruthFault::UnstableCopperNoisyForFastPath,
        "VoipSipAlgOneWayAudio" => GroundTruthFault::VoipSipAlgOneWayAudio,
        "VoipAuth403OrTimeout408" => GroundTruthFault::VoipAuth403OrTimeout408,
        "MokhaberatMdfJumperFault" => GroundTruthFault::MokhaberatMdfJumperFault,
        "RegionalZabbixOutage" => GroundTruthFault::RegionalZabbixOutage {
            problem_id: zbx_id.unwrap_or_else(|| "ZBX-PARDIS-01".into()),
        },
        "TicInternationalTransitLoss" => GroundTruthFault::TicInternationalTransitLoss,
        "PtPAlignmentOrNv2Mismatch" => GroundTruthFault::PtPAlignmentOrNv2Mismatch,
        _ => GroundTruthFault::BgpPeerMisconfigOrDown,
    }
}

pub fn build_call_from_template(tpl: &CaseTemplate, uid: u32) -> ActiveCall {
    let truth = parse_truth(&tpl.truth, tpl.zabbix_problem_id.clone());
    let topology = match tpl.service_tech {
        ServiceTech::SabaFiber => AccessTopology::Fiber {
            olt_host: tpl.center.clone(),
            fsp: tpl.mdf.clone(),
            ont_id: tpl.cabinet.parse().unwrap_or(1),
            ont_sn: tpl.pair.clone(),
        },
        ServiceTech::TdLte => AccessTopology::TdLte {
            cell_id: tpl.center.clone(),
            sector: tpl.cabinet.clone(),
            band: "B40 (2300MHz)".into(),
        },
        ServiceTech::DedicatedSla if tpl.center.starts_with("POP") => {
            AccessTopology::EnterprisePtP {
                pop_site: tpl.center.clone(),
                link_id: tpl.mdf.clone(),
            }
        }
        _ => AccessTopology::Copper {
            center: tpl.center.clone(),
            mdf: tpl.mdf.clone(),
            cabinet: tpl.cabinet.clone(),
            pair: tpl.pair.clone(),
            dslam_port: tpl.dslam_port.clone(),
        },
    };

    let nms = match &topology {
        AccessTopology::Fiber { .. } => {
            let rx = tpl.ont_rx_dbm.unwrap_or(-19.5);
            let cause = tpl.ont_down_cause.unwrap_or(OntDownCause::None);
            AccessNmsState::Fiber {
                control_active: true,
                run_online: cause == OntDownCause::None,
                match_state: true,
                distance_m: 1180,
                last_down_cause: cause,
                ont_rx_dbm: rx,
                tx_dbm: 2.1,
                olt_rx_dbm: rx - 1.1,
                temp_c: 48,
                voltage_v: 3.28,
                bias_ma: 12,
            }
        }
        AccessTopology::TdLte { cell_id, band, .. } => AccessNmsState::TdLte {
            cell_id: cell_id.clone(),
            band: band.clone(),
            rsrp_dbm: -107,
            rsrq_db: -16,
            sinr_db: -1,
            sector_load_pct: 62,
        },
        AccessTopology::EnterprisePtP { .. } => AccessNmsState::PtP {
            ch0_dbm: -56,
            ch1_dbm: -74,
            noise_floor_dbm: -99,
            ccq_tx_pct: 95,
            ccq_rx_pct: 44,
            nv2_cell_radius_km: 5,
            actual_distance_km: 14,
        },
        AccessTopology::Copper { .. } => AccessNmsState::Copper {
            oper_up: truth != GroundTruthFault::DeadLandline20117,
            standard: if tpl.service_tech == ServiceTech::Vdsl2 {
                "VDSL2 Profile 17a".into()
            } else {
                "G992.5-Annex A".into()
            },
            channel_mode: DslProfile::Interleaved,
            g_inp: true,
            sra: true,
            ds_rate_kbps: if tpl.service_tech == ServiceTech::Vdsl2 {
                48000
            } else {
                14200
            },
            ds_max_kbps: if tpl.service_tech == ServiceTech::Vdsl2 {
                55000
            } else {
                18400
            },
            us_rate_kbps: 1024,
            ds_snr_db: tpl.ds_snr,
            us_snr_db: (tpl.ds_snr + 1.4).max(0.0),
            ds_att_db: tpl.ds_att,
            us_att_db: tpl.ds_att * 0.6,
            fec: tpl.crc * 12,
            crc: tpl.crc,
            es: tpl.crc / 10,
            ses: tpl.crc / 60,
            uas: if truth == GroundTruthFault::DeadLandline20117 { 120 } else { 0 },
        },
    };

    let active_session = if tpl.ghost_session {
        Some(IbsngSession {
            session_id: format!("SES-{uid}"),
            username: tpl.service_line.clone(),
            remote_ip: "100.64.8.12".into(),
            nas_ip: "172.16.4.12".into(),
            login_time: "07:40:12".into(),
            duration_secs: 4200,
            is_ghost_lock: true,
            in_mb: 110,
            out_mb: 640,
        })
    } else if tpl.external_ip != "0.0.0.0" {
        Some(IbsngSession {
            session_id: format!("SES-{uid}"),
            username: tpl.service_line.clone(),
            remote_ip: tpl.external_ip.clone(),
            nas_ip: "172.16.4.12".into(),
            login_time: "10:15:00".into(),
            duration_secs: 1800,
            is_ghost_lock: false,
            in_mb: 80,
            out_mb: 450,
        })
    } else {
        None
    };

    let reject_reason = match truth {
        GroundTruthFault::GhostSessionLock => "Simultaneous",
        GroundTruthFault::QuotaExhaustedWalledGarden => "Credit finished",
        GroundTruthFault::WrongPppoePassword => "Wrong password",
        _ => "User-Request",
    };

    let options = vec![
        DialogueOption {
            id: "verify".into(),
            label: "Verify Identity (Owner Name + National ID last 4)".into(),
            required_skill: None,
            action_effect: DialogueEffect::VerifyIdentity,
            customer_reply: format!(
                "I'm {}, National ID ends in {}, line {}.",
                tpl.owner_name, tpl.national_id_last4, tpl.service_line
            ),
            patience_delta: -2,
        },
        DialogueOption {
            id: "empathy".into(),
            label: "[E2] Acknowledge frustration & calm caller".into(),
            required_skill: Some((Skill::Empathy, 2)),
            action_effect: DialogueEffect::DeescalateMood,
            customer_reply: "Alright, sorry for yelling—please just help fix it.".into(),
            patience_delta: 20,
        },
        DialogueOption {
            id: "leds".into(),
            label: "Ask modem LEDs & landline dialtone".into(),
            required_skill: None,
            action_effect: DialogueEffect::AskLedsAndDialtone,
            customer_reply: match truth {
                GroundTruthFault::DeadLandline20117 => {
                    "Picked up the handset—totally silent, zero dialtone, DSL LED is off.".into()
                }
                GroundTruthFault::FiberCustomerPowerOutageDyingGasp => {
                    "Oh wait... the ONT power brick fell out behind the shelf!".into()
                }
                _ => "Power and DSL/PON lights are on; landline has normal dialtone.".into(),
            },
            patience_delta: -3,
        },
        DialogueOption {
            id: "mainjack".into(),
            label: "Coach Direct Main-Jack Test (unplug splitter / POS / cordless)".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachDirectMainJack,
            customer_reply: "Okay, unplugged the card reader and splitter and plugged direct.".into(),
            patience_delta: -5,
        },
        DialogueOption {
            id: "fiber_patch".into(),
            label: "Coach SC/APC fiber patch reseat & bend check".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachReseatFiberPatch,
            customer_reply: "Checked behind the TV—the yellow cable was kinked sharp; straightened and clicked it in.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "mtu".into(),
            label: "Coach WAN PPPoE MTU 1492 in router GUI".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachSetMtu1492,
            customer_reply: "Changed MTU from 1500 to 1492 and hit Save!".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "sip_alg".into(),
            label: "Coach disable SIP ALG under NAT Forwarding > ALG".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachDisableSipAlg,
            customer_reply: "Opened Advanced > NAT Forwarding > ALG and unchecked SIP ALG.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "port_release".into(),
            label: "[B2] Confirm 24h Port Release SLA & expedite MDF".into(),
            required_skill: Some((Skill::Bureaucracy, 2)),
            action_effect: DialogueEffect::Confirm24hPortRelease,
            customer_reply: "Thank you—knowing the expedited tracking code stops me from filing 195.".into(),
            patience_delta: 12,
        },
    ];

    ActiveCall {
        call_id: format!("{}-{uid}", tpl.id),
        dnis: tpl.dnis.clone(),
        caller_id: tpl.caller_id.clone(),
        caller_id_matched: tpl.caller_id_matched,
        identity_verified: false,
        mood: tpl.mood,
        patience: 80,
        talk_secs: 0,
        hold_secs: 0,
        acw_secs: 0,
        transcript: vec![tpl.opening_line.clone()],
        available_options: options,
        used_options: BTreeSet::new(),
        subscriber: Subscriber {
            subscriber_id: uid,
            owner_name: tpl.owner_name.clone(),
            national_id_last4: tpl.national_id_last4.clone(),
            shahkar_verified: true,
            registered_mobile: tpl.mobile.clone(),
            service_line: tpl.service_line.clone(),
            city_region: tpl.city_region.clone(),
            service_tech: tpl.service_tech,
            plan_name: tpl.plan_name.clone(),
            status: parse_status(&tpl.status),
            intl_gb_left: tpl.intl_gb_left,
            dom_gb_left: tpl.dom_gb_left,
            days_left: tpl.days_left,
            topology,
            prior_tickets: vec!["PrevShift: Caller called earlier; no line test logged.".into()],
            has_active_195_warning: tpl.status == "PortReleasePending",
        },
        ibsng: IbsngState {
            user_id: uid,
            username: tpl.service_line.clone(),
            group: tpl.plan_name.clone(),
            remaining_gb: tpl.intl_gb_left,
            locked: false,
            mac_bound: None,
            static_ip: if tpl.external_ip.starts_with("185.") {
                Some(tpl.external_ip.clone())
            } else {
                None
            },
            multi_login_cap: 1,
            active_session,
            logs: vec![IbsngLogEntry {
                time: "23:10:04".into(),
                nas_ip: "172.16.4.12".into(),
                success: tpl.external_ip != "0.0.0.0",
                reason: reject_reason.into(),
                terminate_cause: Some("Lost-Carrier".into()),
            }],
        },
        nms,
        tr069: Tr069State {
            last_inform_mins_ago: if tpl.external_ip == "0.0.0.0" { 180 } else { 2 },
            uptime_secs: 4200,
            firmware: "V2.1.4-Saba".into(),
            external_ip: tpl.external_ip.clone(),
            connected_hosts: 5,
            last_ping_loss_pct: None,
            last_ping_avg_ms: None,
        },
        cpe: CpeLocalState {
            model: tpl.cpe_model,
            wan_mode: "PPPoE".into(),
            vpi_vci: matches!(tpl.service_tech, ServiceTech::Adsl2Plus).then_some((0, 35)),
            mtu: tpl.mtu.unwrap_or(1492),
            sip_alg_enabled: tpl.sip_alg_enabled.unwrap_or(false),
            wifi_24ghz_only: truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck,
            vpn_active: truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck,
            dns_servers: ("Auto".into(), "Auto".into()),
            splitter_bypassed: false,
            main_jack_tested: false,
            fiber_cord_reseated: false,
            modem_repositioned: false,
        },
        truth,
        evidence: BTreeSet::new(),
        remote_fix_applied: false,
        linked_zabbix_id: None,
        auth_violation_recorded: false,
    }
}

pub fn load_embedded_packs() -> Result<Vec<ScenarioPack>, String> {
    let raw_files = [
        include_str!("../../assets/scenarios/rank1_trainee.toml"),
        include_str!("../../assets/scenarios/rank2_tier1.toml"),
        include_str!("../../assets/scenarios/rank3_tier2.toml"),
        include_str!("../../assets/scenarios/rank4_noc.toml"),
    ];
    let mut packs = Vec::with_capacity(raw_files.len());
    for raw in raw_files {
        let pack: ScenarioPack = toml::from_str(raw).map_err(|e| e.to_string())?;
        packs.push(pack);
    }
    Ok(packs)
}
```

Create `src/content/generator.rs`:
```rust
use crate::content::scenarios::{ScenarioPack, build_call_from_template};
use crate::sim::models::{ActiveCall, Rank, ZabbixProblem, ZabbixSeverity};
use rand::Rng;
use rand::seq::SliceRandom;

pub fn assemble_shift<R: Rng + ?Sized>(
    packs: &[ScenarioPack],
    rank: Rank,
    shift_number: u32,
    count: usize,
    rng: &mut R,
) -> (Vec<ActiveCall>, Vec<ZabbixProblem>) {
    let mut pool = Vec::new();
    for pack in packs {
        if pack.rank <= rank {
            pool.extend(pack.cases.iter().cloned());
        }
    }
    pool.shuffle(rng);

    let mut queue = Vec::with_capacity(count);
    for idx in 0..count {
        let tpl = &pool[idx % pool.len()];
        let uid = 10_000 + shift_number * 100 + idx as u32;
        queue.push(build_call_from_template(tpl, uid));
    }

    let zabbix = if rank >= Rank::NocEnterprise {
        vec![ZabbixProblem {
            id: "ZBX-PARDIS-01".into(),
            severity: ZabbixSeverity::High,
            host: "OLT-Pardis-01".into(),
            problem: "PON 0/1/2 — 14 ONTs LOS (Excavation Cut Alert)".into(),
            duration_mins: 9,
            acked: false,
            matches_region: Some("Pardis".into()),
        }]
    } else {
        vec![ZabbixProblem {
            id: "ZBX-INFO-01".into(),
            severity: ZabbixSeverity::Warning,
            host: "BRAS-Tehran-02".into(),
            problem: "Minor evening session spike (Nominal SLA)".into(),
            duration_mins: 4,
            acked: true,
            matches_region: None,
        }]
    };

    (queue, zabbix)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test content::tests`
Expected: PASS (1 passed).

- [ ] **Step 5: Commit**

```bash
git add src/lib.rs src/content/ assets/scenarios/
git commit -m "feat(content): add Sabanet TOML scenario packs and seeded shift generator"
```

---

### Task 7: Versioned Career Save / Load

**Files:**
- Create: `src/save.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `sim::models::{AgentProfile, DelayedConsequence}`
- Produces: `pub struct SaveFile { pub schema_version: u32, pub seed: u64, pub profile: AgentProfile, pub pending_consequences: Vec<DelayedConsequence> }`, `pub fn default_save_path() -> PathBuf`, `pub fn save_career(path: &Path, data: &SaveFile) -> Result<(), SaveError>`, `pub fn load_career(path: &Path) -> Result<Option<SaveFile>, SaveError>`.

- [ ] **Step 1: Update `src/lib.rs` and write failing test in `src/save.rs`**

Update `src/lib.rs`:
```rust
pub mod content;
pub mod save;
pub mod sim;
```

Create `src/save.rs` with tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::{AgentProfile, DelayedConsequence, DelayedConsequenceKind};

    #[test]
    fn save_and_load_roundtrip_preserves_profile_and_consequences() {
        let dir = std::env::temp_dir().join("sabanet_rpg_save_test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("career.json");

        let mut profile = AgentProfile::new();
        profile.xp = 240;
        let data = SaveFile {
            schema_version: CURRENT_SCHEMA_VERSION,
            seed: 99,
            profile,
            pending_consequences: vec![DelayedConsequence {
                trigger_on_shift: 3,
                kind: DelayedConsequenceKind::FastPathCallback,
                subscriber_name: "Peyman".into(),
                summary: "Callback pending".into(),
                qa_delta: -15,
                credibility_delta: 0,
                nerves_delta: -10,
            }],
        };

        save_career(&path, &data).unwrap();
        let loaded = load_career(&path).unwrap().unwrap();
        assert_eq!(loaded, data);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_save_creates_bak_and_returns_error() {
        let dir = std::env::temp_dir().join("sabanet_rpg_corrupt_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("career.json");
        std::fs::write(&path, "{not valid json").unwrap();

        let err = load_career(&path).unwrap_err();
        assert!(matches!(err, SaveError::CorruptOrUnsupported(_)));
        assert!(dir.join("career.json.bak").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test save::tests`
Expected: FAIL because `save_career` / `SaveFile` are not implemented yet.

- [ ] **Step 3: Implement `src/save.rs`**

```rust
use crate::sim::models::{AgentProfile, DelayedConsequence};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFile {
    pub schema_version: u32,
    pub seed: u64,
    pub profile: AgentProfile,
    pub pending_consequences: Vec<DelayedConsequence>,
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("I/O error accessing save file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Corrupt or unsupported save file (backed up to .bak): {0}")]
    CorruptOrUnsupported(String),
}

pub fn default_save_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("sabanet-1524-rpg").join("save.json")
}

pub fn save_career(path: &Path, data: &SaveFile) -> Result<(), SaveError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| SaveError::CorruptOrUnsupported(e.to_string()))?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn load_career(path: &Path) -> Result<Option<SaveFile>, SaveError> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    match serde_json::from_str::<SaveFile>(&raw) {
        Ok(save) if save.schema_version == CURRENT_SCHEMA_VERSION => Ok(Some(save)),
        Ok(save) => {
            backup_corrupt(path)?;
            Err(SaveError::CorruptOrUnsupported(format!(
                "Expected schema v{}, found v{}",
                CURRENT_SCHEMA_VERSION, save.schema_version
            )))
        }
        Err(e) => {
            backup_corrupt(path)?;
            Err(SaveError::CorruptOrUnsupported(e.to_string()))
        }
    }
}

fn backup_corrupt(path: &Path) -> Result<(), SaveError> {
    let mut bak = path.as_os_str().to_os_string();
    bak.push(".bak");
    let bak_path = PathBuf::from(bak);
    if path.exists() {
        std::fs::rename(path, bak_path)?;
    }
    Ok(())
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test save::tests`
Expected: PASS (2 passed).

- [ ] **Step 5: Commit**

```bash
git add src/lib.rs src/save.rs
git commit -m "feat(save): implement versioned career JSON persistence with corrupt backup"
```

---

### Task 8: Terminal Guard, UI State, Header HUD & Call/ACW Pane

**Files:**
- Create: `src/tui/terminal.rs`
- Create: `src/tui/app.rs`
- Create: `src/tui/views/mod.rs`
- Create: `src/tui/views/header.rs`
- Create: `src/tui/views/call_acw.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `sim::{ShiftEngine, SimAction}`, `sim::models::*`, `sim::state_machine::AcwSubmission`
- Produces: `pub struct TerminalGuard`, `pub fn install_panic_hook()`, `pub enum FocusPane { CallOrAcw, Portal }`, `pub enum PortalTab { Crm, Ibsng, Nms, AcsCpe, Cli, Zabbix }`, `pub struct AcwFormState`, `pub struct UiState`, `pub fn render_header(...)`, `pub fn render_call_acw(...)`.

- [ ] **Step 1: Add `pub mod tui;` in `src/lib.rs` and write failing test in `src/tui/app.rs`**

Update `src/lib.rs`:
```rust
pub mod content;
pub mod save;
pub mod sim;
pub mod tui;
```

Create `src/tui/mod.rs` placeholder:
```rust
pub mod app;
pub mod terminal;
pub mod views;
```

Create `src/tui/app.rs` with failing unit test:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acw_form_cycles_categories_causes_and_builds_submission() {
        let mut form = AcwFormState::default();
        form.next_category();
        form.next_root_cause();
        form.next_disposition();
        form.note = "Cleared Ghost Lock in IBSng".into();
        let sub = form.to_submission(None);
        assert_eq!(sub.note, "Cleared Ghost Lock in IBSng");
        assert_ne!(sub.category, TicketCategory::PhysicalLine);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test tui::app::tests`
Expected: FAIL because `AcwFormState`, `terminal`, and `views` do not exist yet.

- [ ] **Step 3: Implement `src/tui/terminal.rs`, `src/tui/app.rs`, `src/tui/views/header.rs`, `src/tui/views/call_acw.rs`, and `src/tui/views/mod.rs`**

Create `src/tui/terminal.rs`:
```rust
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, Stdout};

pub struct TerminalGuard {
    pub terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    pub fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

pub fn install_panic_hook() {
    let orig = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        orig(info);
    }));
}
```

Create `src/tui/app.rs`:
```rust
use crate::sim::models::{Disposition, RootCauseCode, TicketCategory};
use crate::sim::state_machine::AcwSubmission;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    CallOrAcw,
    Portal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalTab {
    Crm = 0,
    Ibsng = 1,
    Nms = 2,
    AcsCpe = 3,
    Cli = 4,
    Zabbix = 5,
}

impl PortalTab {
    pub fn all() -> [Self; 6] {
        [
            Self::Crm,
            Self::Ibsng,
            Self::Nms,
            Self::AcsCpe,
            Self::Cli,
            Self::Zabbix,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Crm => "[1]CRM/ecare",
            Self::Ibsng => "[2]IBSng",
            Self::Nms => "[3]Access NMS",
            Self::AcsCpe => "[4]ACS/CPE",
            Self::Cli => "[5]Terminal CLI",
            Self::Zabbix => "[6]Zabbix NOC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IbsngSubTab {
    UserInfo,
    OnlineUsers,
    ConnectionLogs,
}

#[derive(Debug, Clone)]
pub struct AcwFormState {
    pub field_idx: usize,
    pub category_idx: usize,
    pub cause_idx: usize,
    pub disposition_idx: usize,
    pub note: String,
}

impl Default for AcwFormState {
    fn default() -> Self {
        Self {
            field_idx: 0,
            category_idx: 0,
            cause_idx: 0,
            disposition_idx: 0,
            note: "Checked telemetry and resolved per SOP".into(),
        }
    }
}

impl AcwFormState {
    pub const CATEGORIES: [TicketCategory; 8] = [
        TicketCategory::PhysicalLine,
        TicketCategory::AuthPppoe,
        TicketCategory::SpeedPing,
        TicketCategory::BillingFup,
        TicketCategory::VoipSip,
        TicketCategory::PortRelease195,
        TicketCategory::OutageNoc,
        TicketCategory::EnterpriseBgpPtP,
    ];

    pub const CAUSES: [RootCauseCode; 16] = [
        RootCauseCode::AuthCredentialsOrLock,
        RootCauseCode::BillingOrFupThrottle,
        RootCauseCode::CustomerInternalWiring,
        RootCauseCode::CustomerCpeOrWifiConfig,
        RootCauseCode::CustomerPowerOutage,
        RootCauseCode::ExternalFiberCut,
        RootCauseCode::MokhaberatLineOrMdf,
        RootCauseCode::Landline20117Fault,
        RootCauseCode::TdLteCoverageOrSector,
        RootCauseCode::MtuOrDnsRouting,
        RootCauseCode::CgnatLimitation,
        RootCauseCode::PortReleaseSla,
        RootCauseCode::VoipSipOrAlg,
        RootCauseCode::RegionalZabbixOutage,
        RootCauseCode::TicUpstreamLoss,
        RootCauseCode::EnterprisePtPOrBgp,
    ];

    pub const DISPOSITIONS: [Disposition; 11] = [
        Disposition::SolvedRemotely,
        Disposition::ResolvedIbsng,
        Disposition::ResolvedProfileOrReset,
        Disposition::GuidedCpeConfig,
        Disposition::LinkMasterZabbixIncident,
        Disposition::EscalateMokhaberatMdf,
        Disposition::DispatchFieldTech,
        Disposition::ReferLandline20117,
        Disposition::EscalateTier2,
        Disposition::TransferSalesOrBilling,
        Disposition::ProcessPortRelease,
    ];

    pub fn next_category(&mut self) {
        self.category_idx = (self.category_idx + 1) % Self::CATEGORIES.len();
    }

    pub fn next_root_cause(&mut self) {
        self.cause_idx = (self.cause_idx + 1) % Self::CAUSES.len();
    }

    pub fn next_disposition(&mut self) {
        self.disposition_idx = (self.disposition_idx + 1) % Self::DISPOSITIONS.len();
    }

    pub fn current_category(&self) -> TicketCategory {
        Self::CATEGORIES[self.category_idx]
    }

    pub fn current_cause(&self) -> RootCauseCode {
        Self::CAUSES[self.cause_idx]
    }

    pub fn current_disposition(&self) -> Disposition {
        Self::DISPOSITIONS[self.disposition_idx]
    }

    pub fn to_submission(&self, linked_zabbix_id: Option<String>) -> AcwSubmission {
        AcwSubmission {
            category: self.current_category(),
            root_cause: self.current_cause(),
            disposition: self.current_disposition(),
            linked_zabbix_id,
            note: self.note.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UiState {
    pub focus: FocusPane,
    pub tab: PortalTab,
    pub ibsng_subtab: IbsngSubTab,
    pub dialogue_cursor: usize,
    pub zabbix_cursor: usize,
    pub cli_input: String,
    pub cli_history: Vec<String>,
    pub cli_hist_pos: Option<usize>,
    pub acw_form: AcwFormState,
    pub manual_open: bool,
    pub manual_query: String,
    pub status_banner: String,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            focus: FocusPane::CallOrAcw,
            tab: PortalTab::Crm,
            ibsng_subtab: IbsngSubTab::OnlineUsers,
            dialogue_cursor: 0,
            zabbix_cursor: 0,
            cli_input: String::new(),
            cli_history: vec![],
            cli_hist_pos: None,
            acw_form: AcwFormState::default(),
            manual_open: false,
            manual_query: String::new(),
            status_banner: "1524 Workstation Online — Wait for ring or press [b] for Tea Break".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acw_form_cycles_categories_causes_and_builds_submission() {
        let mut form = AcwFormState::default();
        form.next_category();
        form.next_root_cause();
        form.next_disposition();
        form.note = "Cleared Ghost Lock in IBSng".into();
        let sub = form.to_submission(None);
        assert_eq!(sub.note, "Cleared Ghost Lock in IBSng");
        assert_ne!(sub.category, TicketCategory::PhysicalLine);
    }
}
```

Create `src/tui/views/header.rs`:
```rust
use crate::sim::ShiftEngine;
use crate::sim::models::{Cra195Risk, CtiState, ZabbixSeverity};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

pub fn render_header(f: &mut Frame, area: Rect, engine: &ShiftEngine) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(2)])
        .split(area);

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(rows[0]);

    let (caller_txt, auth_badge, timer_secs) = match &engine.active_call {
        Some(c) => (
            format!("{} ({})", c.caller_id, c.dnis),
            if c.identity_verified { "[VERIFIED]" } else { "[UNVERIFIED]" },
            c.talk_secs + c.hold_secs + c.acw_secs,
        ),
        None => ("None".into(), "[IDLE]", 0),
    };
    let cti_color = match engine.cti {
        CtiState::Ringing => Color::Yellow,
        CtiState::Talking => Color::Green,
        CtiState::Hold => Color::Cyan,
        CtiState::AcwWrapUp => Color::Magenta,
        _ => Color::Gray,
    };

    let cti_line = Line::from(vec![
        Span::styled(
            format!(" CTI [{:?}] {:02}:{:02} ", engine.cti, timer_secs / 60, timer_secs % 60),
            Style::default().fg(cti_color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "| Q:{} | Caller: {} {}",
            engine.queue.len(),
            caller_txt,
            auth_badge
        )),
    ]);
    f.render_widget(
        Paragraph::new(cti_line).block(Block::default().borders(Borders::ALL).title("1524-Tech Softphone")),
        top_cols[0],
    );

    let risk_color = match engine.profile.cra_195_risk {
        Cra195Risk::Low => Color::Green,
        Cra195Risk::Elevated => Color::Yellow,
        Cra195Risk::Audit => Color::Red,
    };
    let hud_line = Line::from(vec![
        Span::raw(format!(
            " {} | S{} | Nerves:{}% | FCR:{}% | QA:{}% | ",
            engine.profile.rank.label(),
            engine.profile.shift_number,
            engine.profile.nerves,
            engine.kpis.fcr_percent(),
            engine.kpis.qa_score
        )),
        Span::styled(
            format!("195:{:?}", engine.profile.cra_195_risk),
            Style::default().fg(risk_color).add_modifier(Modifier::BOLD),
        ),
    ]);
    f.render_widget(
        Paragraph::new(hud_line).block(Block::default().borders(Borders::ALL).title("Agent HUD")),
        top_cols[1],
    );

    let alert_text = engine
        .zabbix
        .iter()
        .max_by_key(|z| z.severity)
        .map(|z| {
            let tag = match z.severity {
                ZabbixSeverity::Disaster => "[DISASTER]",
                ZabbixSeverity::High => "[HIGH]",
                ZabbixSeverity::Average => "[AVG]",
                ZabbixSeverity::Warning => "[WARN]",
            };
            format!(
                " ZABBIX NOC: {tag} {} — {} ({}m | Ack:{})",
                z.host,
                z.problem,
                z.duration_mins,
                if z.acked { "Yes" } else { "No" }
            )
        })
        .unwrap_or_else(|| " ZABBIX NOC: All Core AS39501 Systems Nominal".into());
    f.render_widget(
        Paragraph::new(alert_text).style(Style::default().fg(Color::Black).bg(Color::Yellow)),
        rows[1],
    );
}
```

Create `src/tui/views/call_acw.rs`:
```rust
use crate::sim::ShiftEngine;
use crate::sim::models::{CtiState, Skill};
use crate::tui::app::{FocusPane, UiState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap},
};

pub fn render_call_acw(f: &mut Frame, area: Rect, engine: &ShiftEngine, ui: &UiState) {
    let border_style = if ui.focus == FocusPane::CallOrAcw {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    if engine.cti == CtiState::AcwWrapUp {
        let lines = vec![
            Line::from(Span::styled(
                "ACW Wrap-Up Disposition (Tab=Next Field, Space=Cycle, Enter=Submit)",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(format!(
                "{} Category    : {:?}",
                if ui.acw_form.field_idx == 0 { ">" } else { " " },
                ui.acw_form.current_category()
            )),
            Line::from(format!(
                "{} Root Cause  : {:?}",
                if ui.acw_form.field_idx == 1 { ">" } else { " " },
                ui.acw_form.current_cause()
            )),
            Line::from(format!(
                "{} Disposition : {:?}",
                if ui.acw_form.field_idx == 2 { ">" } else { " " },
                ui.acw_form.current_disposition()
            )),
            Line::from(format!(
                "{} Work Note   : {}",
                if ui.acw_form.field_idx == 3 { ">" } else { " " },
                ui.acw_form.note
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Press [Enter] to Submit ACW & return Ready",
                Style::default().fg(Color::Green),
            )),
        ];
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).border_style(border_style).title("ACW Wrap-Up")),
            area,
        );
        return;
    }

    let Some(call) = &engine.active_call else {
        let msg = match engine.cti {
            CtiState::Break(_) => "On Break — press [b] to return Ready.".into(),
            CtiState::ShiftEnded => format!(
                "SHIFT {} COMPLETE\n\nRank: {}\nXP: {} | Unspent Skill Points: {}\nStats -> Tech:{}  Empathy:{}  Bureaucracy:{}\nKPIs  -> Calls:{}  FCR:{}%  QA:{}%  Avg CSAT:{:.1}\n\nSpend Skill Points: [1] +Tech  [2] +Empathy  [3] +Bureaucracy\nPress [Enter] to start next shift (saved automatically).",
                engine.profile.shift_number,
                engine.profile.rank.label(),
                engine.profile.xp,
                engine.profile.skill_points,
                engine.profile.stats.tech,
                engine.profile.stats.empathy,
                engine.profile.stats.bureaucracy,
                engine.kpis.calls_handled,
                engine.kpis.fcr_percent(),
                engine.kpis.qa_score,
                engine.kpis.avg_csat()
            ),
            _ => "Waiting for inbound 1524 call...".into(),
        };
        f.render_widget(
            Paragraph::new(msg).wrap(Wrap { trim: false }).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style)
                    .title("Call & Dialogue"),
            ),
            area,
        );
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(6),
            Constraint::Length(10),
        ])
        .split(area);

    let patience_gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(format!(
            "{} | Mood: {:?} | Patience",
            call.subscriber.owner_name, call.mood
        )))
        .gauge_style(Style::default().fg(if call.patience > 40 { Color::Green } else { Color::Red }))
        .percent(call.patience.clamp(0, 100) as u16);
    f.render_widget(patience_gauge, chunks[0]);

    let transcript_lines: Vec<Line> = call
        .transcript
        .iter()
        .rev()
        .take(12)
        .rev()
        .map(|s| Line::from(s.as_str()))
        .collect();
    f.render_widget(
        Paragraph::new(transcript_lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).border_style(border_style).title("Transcript")),
        chunks[1],
    );

    if engine.cti == CtiState::Ringing {
        f.render_widget(
            Paragraph::new("Incoming 1524 call! Press [a] to Answer.")
                .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .block(Block::default().borders(Borders::ALL).title("Actions")),
            chunks[2],
        );
    } else {
        let items: Vec<ListItem> = call
            .available_options
            .iter()
            .enumerate()
            .map(|(i, opt)| {
                let marker = if i == ui.dialogue_cursor { ">" } else { " " };
                let locked = opt.required_skill.is_some_and(|(sk, req)| {
                    let cur = match sk {
                        Skill::Tech => engine.profile.stats.tech,
                        Skill::Empathy => engine.profile.stats.empathy,
                        Skill::Bureaucracy => engine.profile.stats.bureaucracy,
                    };
                    cur < req
                });
                let style = if locked {
                    Style::default().fg(Color::DarkGray)
                } else if i == ui.dialogue_cursor {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(format!("{marker} {}", opt.label)).style(style)
            })
            .collect();
        f.render_widget(
            List::new(items).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style)
                    .title("Dialogue / Coaching ([Up/Down] + [Enter])"),
            ),
            chunks[2],
        );
    }
}
```

Create minimal `src/tui/views/mod.rs` (expanded in Task 9):
```rust
pub mod call_acw;
pub mod header;
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test tui::app::tests`
Expected: PASS (1 passed).

- [ ] **Step 5: Commit**

```bash
git add src/lib.rs src/tui/
git commit -m "feat(tui): add terminal guard, UI state, CTI header HUD, and call/ACW pane"
```

---

### Task 9: Portal Views, CLI Tab, Searchable Field Manual & Main Loop

**Files:**
- Create: `src/tui/views/portals.rs`
- Create: `src/tui/views/cli_tab.rs`
- Create: `src/tui/views/manual.rs`
- Modify: `src/tui/views/mod.rs`
- Modify: `src/tui/mod.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `sim::*`, `content::build_shift_queue`, `save::*`, `tui::app::*`, `tui::terminal::*`, `tui::views::{header, call_acw}`
- Produces: `pub fn render_workspace(f: &mut Frame, engine: &ShiftEngine, ui: &UiState)`, `pub fn run_tui_app(engine: ShiftEngine, save_path: PathBuf, seed: u64) -> io::Result<()>`.

- [ ] **Step 1: Write failing layout test in `src/tui/views/mod.rs`**

Create `src/tui/views/portals.rs`, `src/tui/views/cli_tab.rs`, `src/tui/views/manual.rs`, and update `src/tui/views/mod.rs` starting with the test:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::build_shift_queue;
    use crate::sim::ShiftEngine;
    use crate::sim::models::{AgentProfile, Rank};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn small_terminal_renders_resize_guard_without_panic() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 1, 2);
        let engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let ui = UiState::default();
        terminal.draw(|f| render_workspace(f, &engine, &ui)).unwrap();
        let buf = terminal.backend().buffer();
        let text: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(text.contains("100x30"));
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test tui::views::tests`
Expected: FAIL because `render_workspace` does not exist yet.

- [ ] **Step 3: Implement `portals.rs`, `cli_tab.rs`, `manual.rs`, `views/mod.rs`, `tui/mod.rs`, and `src/main.rs`**

Create `src/tui/views/portals.rs`:
```rust
use crate::sim::ShiftEngine;
use crate::sim::diagnostics::format_huawei_nms;
use crate::sim::models::CpeModel;
use crate::tui::app::{FocusPane, IbsngSubTab, PortalTab, UiState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Tabs, Wrap},
};

pub fn render_portals(f: &mut Frame, area: Rect, engine: &ShiftEngine, ui: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(8)])
        .split(area);

    let titles: Vec<Line> = PortalTab::all()
        .iter()
        .map(|t| Line::from(t.label()))
        .collect();
    let tabs = Tabs::new(titles)
        .select(ui.tab as usize)
        .block(Block::default().borders(Borders::ALL).title("Sabanet Workstation"))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
    f.render_widget(tabs, chunks[0]);

    let border = if ui.focus == FocusPane::Portal {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let Some(call) = &engine.active_call else {
        if ui.tab == PortalTab::Zabbix {
            render_zabbix(f, chunks[1], engine, ui, border);
        } else {
            f.render_widget(
                Paragraph::new("No active subscriber loaded.")
                    .block(Block::default().borders(Borders::ALL).border_style(border)),
                chunks[1],
            );
        }
        return;
    };

    match ui.tab {
        PortalTab::Crm => {
            let sub = &call.subscriber;
            let lines = vec![
                Line::from(format!("Subscriber ID : {} | Owner: {} (NID *{})", sub.subscriber_id, sub.owner_name, sub.national_id_last4)),
                Line::from(format!("Line / Mobile : {} / {} | Shahkar: {}", sub.service_line, sub.registered_mobile, sub.shahkar_verified)),
                Line::from(format!("Region / Plan : {} | {} ({:?})", sub.city_region, sub.plan_name, sub.service_tech)),
                Line::from(format!("Account State : {:?} | Days Left: {} | 195 Warn: {}", sub.status, sub.days_left, sub.has_active_195_warning)),
                Line::from(format!("Traffic Left  : Intl {:.1} GB | Domestic {:.1} GB", sub.intl_gb_left, sub.dom_gb_left)),
                Line::from(format!("Topology      : {:?}", sub.topology)),
                Line::from(format!("Prior Tickets : {}", sub.prior_tickets.join(" ; "))),
            ];
            f.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .block(Block::default().borders(Borders::ALL).border_style(border).title("CRM / ecare.sabanet.ir")),
                chunks[1],
            );
        }
        PortalTab::Ibsng => {
            let ib = &call.ibsng;
            let mut lines = vec![
                Line::from(Span::styled(
                    format!("IBSng [{:?}] | [s] Switch Sub-Tab | [k] Kill | [c] Clear Ghost | [m] Clear MAC", ui.ibsng_subtab),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];
            match ui.ibsng_subtab {
                IbsngSubTab::UserInfo => {
                    lines.push(Line::from(format!("User ID: {} | Username: {} | Group: {}", ib.user_id, ib.username, ib.group)));
                    lines.push(Line::from(format!("Remaining GB: {:.1} | Locked: {} | MAC Bind: {:?} | Static IP: {:?}", ib.remaining_gb, ib.locked, ib.mac_bound, ib.static_ip)));
                }
                IbsngSubTab::OnlineUsers => {
                    if let Some(s) = &ib.active_session {
                        lines.push(Line::from("UserID | Username    | NAS IP      | Remote IP    | Login    | GhostLock"));
                        lines.push(Line::from(format!(
                            "{:<6} | {:<11} | {:<11} | {:<12} | {:<8} | {}",
                            ib.user_id, s.username, s.nas_ip, s.remote_ip, s.login_time, s.is_ghost_lock
                        )));
                    } else {
                        lines.push(Line::from("Online Users: <no active session>"));
                    }
                }
                IbsngSubTab::ConnectionLogs => {
                    for log in &ib.logs {
                        lines.push(Line::from(format!(
                            "{} | NAS {} | ok={} | Reason: {} | Term: {:?}",
                            log.time, log.nas_ip, log.success, log.reason, log.terminate_cause
                        )));
                    }
                }
            }
            f.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .style(Style::default().fg(Color::Black).bg(Color::Gray))
                    .block(Block::default().borders(Borders::ALL).border_style(border).title("IBSng AAA Admin")),
                chunks[1],
            );
        }
        PortalTab::Nms => {
            let mut lines: Vec<Line> = format_huawei_nms(&call.nms, &call.subscriber.topology)
                .into_iter()
                .map(Line::from)
                .collect();
            lines.push(Line::from(""));
            lines.push(Line::from("Actions: [r] Port Reset | [f] Fast Path | [i] Interleaved / Stable Cap | [l] Mark Line Inspected"));
            f.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .block(Block::default().borders(Borders::ALL).border_style(border).title("Huawei Access NMS")),
                chunks[1],
            );
        }
        PortalTab::AcsCpe => {
            let cpe_hint = match call.cpe.model {
                CpeModel::TpLinkW8961N => "192.168.1.1 -> Interface Setup > Internet | Status > Device Info (No SIP ALG GUI toggle)",
                CpeModel::TpLinkW9970 => "192.168.1.1 -> Advanced > Status > DSL Status | NAT Forwarding > ALG",
                CpeModel::HuaweiHg8245H => "192.168.100.1 -> Status > Optical Information | WAN Information",
                CpeModel::HuaweiB612 => "192.168.8.1 -> Advanced > System > Device Information",
            };
            let lines = vec![
                Line::from(format!("GenieACS Last Inform: {} mins ago | Uptime: {}s | FW: {}", call.tr069.last_inform_mins_ago, call.tr069.uptime_secs, call.tr069.firmware)),
                Line::from(format!("WANPPPConnection.ExternalIPAddress: {} | Hosts: {}", call.tr069.external_ip, call.tr069.connected_hosts)),
                Line::from(format!("Last IPPingDiagnostics: loss={:?}% avg={:?}ms", call.tr069.last_ping_loss_pct, call.tr069.last_ping_avg_ms)),
                Line::from("ACS Actions: [p] Run IPPingDiagnostics | [r] Remote Reboot"),
                Line::from(""),
                Line::from(Span::styled("Customer CPE Coach Mirror:", Style::default().add_modifier(Modifier::BOLD))),
                Line::from(format!("Model: {:?} | Path: {}", call.cpe.model, cpe_hint)),
                Line::from(format!("WAN: {} | VPI/VCI: {:?} | MTU: {} | SIP ALG: {} | VPN: {}", call.cpe.wan_mode, call.cpe.vpi_vci, call.cpe.mtu, call.cpe.sip_alg_enabled, call.cpe.vpn_active)),
            ];
            f.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: false })
                    .block(Block::default().borders(Borders::ALL).border_style(border).title("TR-069 / ACS & CPE Mirror")),
                chunks[1],
            );
        }
        PortalTab::Cli => super::cli_tab::render_cli_tab(f, chunks[1], engine, ui, border),
        PortalTab::Zabbix => render_zabbix(f, chunks[1], engine, ui, border),
    }
}

fn render_zabbix(f: &mut Frame, area: Rect, engine: &ShiftEngine, ui: &UiState, border: Style) {
    let mut lines = vec![
        Line::from("Severity  | Host            | Problem                              | Dur  | Ack"),
    ];
    for (idx, z) in engine.zabbix.iter().enumerate() {
        let marker = if idx == ui.zabbix_cursor { ">" } else { " " };
        lines.push(Line::from(format!(
            "{marker}{:<8?} | {:<15} | {:<36} | {:>3}m | {}",
            z.severity, z.host, z.problem, z.duration_mins, if z.acked { "Yes" } else { "No" }
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from("Actions: [a] Ack Selected | [l] Link Active Call to Selected Problem"));
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).border_style(border).title("Zabbix NOC Problems")),
        area,
    );
}
```

Create `src/tui/views/cli_tab.rs`:
```rust
use crate::sim::ShiftEngine;
use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Wrap},
};

pub fn render_cli_tab(
    f: &mut Frame,
    area: Rect,
    engine: &ShiftEngine,
    ui: &UiState,
    border: Style,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(3)])
        .split(area);

    let history_lines: Vec<Line> = engine
        .last_cli_output
        .iter()
        .rev()
        .take(18)
        .rev()
        .map(|l| Line::from(l.as_str()))
        .collect();
    f.render_widget(
        Paragraph::new(history_lines)
            .style(Style::default().fg(Color::Green).bg(Color::Black))
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).border_style(border).title("Diagnostics Terminal (AS39501)")),
        chunks[0],
    );

    f.render_widget(
        Paragraph::new(format!("ops@sabanet:~$ {}_", ui.cli_input))
            .style(Style::default().fg(Color::Green).bg(Color::Black))
            .block(Block::default().borders(Borders::ALL).title("Command Input (Enter=Run, Tab=Autocomplete, Esc=Exit CLI Focus)")),
        chunks[1],
    );
}
```

Create `src/tui/views/manual.rs`:
```rust
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

const ENTRIES: &[(&str, &str)] = &[
    ("PPPoE / VPI / VCI", "Sabanet ADSL2+: PPPoE, VPI=0, VCI=35, MTU=1492 (1480 fallback)."),
    ("Error 691 / IBSng", "Wrong password, expired quota (Credit finished), or Ghost Lock (Simultaneous). Use Clear for Ghost Lock; Kill drops active NAS."),
    ("ADSL SNR & Attenuation", "SNR >10 dB normal, <6 dB drops. Attenuation <40 dB normal, >55 dB severe. Test Direct Main-Jack before Mokhaberat ticket."),
    ("SabaFiber GPON", "ONT Rx -8..-27 dBm healthy (<-28 critical). Last down cause: dying-gasp=power out, los/losi=fiber cut/unplugged, lofi=bad splice."),
    ("TD-LTE Metrics", "RSRP >-90 good / <-110 dead. SINR >13 good / <0 critical. Good RSRP + bad SINR = multipath/interference."),
    ("VoIP (Sabafon/Sabatel)", "One-Way Audio is usually SIP ALG enabled on CPE (disable under NAT > ALG). TD-W8961N lacks GUI toggle."),
    ("MTR Interpretation", "Intermediate hop Loss% with 0.0% at final hop = core ICMP rate limiting (healthy!). Only persistent final-hop loss is real."),
    ("20117 vs Mokhaberat MDF", "Dead landline dialtone goes to Mokhaberat 20117. High CRC/low SNR after Direct Main-Jack + Port Reset goes to MDF ticket."),
    ("Port Release & 195", "Sabanet SLA for Port Release (تخلیه) is 24 business hours; delays escalate to CRA 195 regulatory audits."),
];

pub fn render_manual_modal(f: &mut Frame, area: Rect, query: &str) {
    let popup = Rect {
        x: area.width / 10,
        y: area.height / 10,
        width: (area.width * 8) / 10,
        height: (area.height * 8) / 10,
    };
    f.render_widget(Clear, popup);

    let q = query.to_lowercase();
    let mut lines = vec![
        Line::from(Span::styled(
            format!("Sabanet Field Manual (Paused) | Filter: {}_   [Esc/? to close]", query),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];
    for (title, body) in ENTRIES {
        if q.is_empty() || title.to_lowercase().contains(&q) || body.to_lowercase().contains(&q) {
            lines.push(Line::from(Span::styled(*title, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(format!("  {body}")));
        }
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title("Field Manual")),
        popup,
    );
}
```

Update `src/tui/views/mod.rs`:
```rust
pub mod call_acw;
pub mod cli_tab;
pub mod header;
pub mod manual;
pub mod portals;

use crate::sim::ShiftEngine;
use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
};

pub fn render_workspace(f: &mut Frame, engine: &ShiftEngine, ui: &UiState) {
    let area = f.area();
    if area.width < 100 || area.height < 30 {
        let msg = format!(
            "Terminal too small ({}x{}). Resize to at least 100x30 for Sabanet 1524 Desk.",
            area.width, area.height
        );
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(Color::Yellow))
                .block(Block::default().borders(Borders::ALL).title("Resize Required")),
            area,
        );
        return;
    }

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(15),
            Constraint::Length(2),
        ])
        .split(area);

    header::render_header(f, root[0], engine);

    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(root[1]);

    call_acw::render_call_acw(f, main_cols[0], engine, ui);
    portals::render_portals(f, main_cols[1], engine, ui);

    let footer = format!(
        " {} | 1-6:Tabs | Tab:Pane | v:Verify h:Hold x:Hangup b:Break ?:Manual q:Quit",
        ui.status_banner
    );
    f.render_widget(
        Paragraph::new(footer).style(Style::default().fg(Color::White).bg(Color::DarkGray)),
        root[2],
    );

    if ui.manual_open {
        manual::render_manual_modal(f, area, &ui.manual_query);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::build_shift_queue;
    use crate::sim::ShiftEngine;
    use crate::sim::models::{AgentProfile, Rank};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn small_terminal_renders_resize_guard_without_panic() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 1, 2);
        let engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let ui = UiState::default();
        terminal.draw(|f| render_workspace(f, &engine, &ui)).unwrap();
        let buf = terminal.backend().buffer();
        let text: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(text.contains("100x30"));
    }
}
```

Update `src/tui/mod.rs`:
```rust
pub mod app;
pub mod terminal;
pub mod views;

use crate::content::build_shift_queue;
use crate::save::{CURRENT_SCHEMA_VERSION, SaveFile, save_career};
use crate::sim::{ShiftEngine, SimAction};
use crate::sim::models::{BreakKind, CtiState, DslProfile, SimEvent, Skill};
use app::{FocusPane, IbsngSubTab, PortalTab, UiState};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use terminal::{TerminalGuard, install_panic_hook};
use views::render_workspace;

pub fn run_tui_app(
    mut engine: ShiftEngine,
    save_path: PathBuf,
    seed: u64,
) -> io::Result<()> {
    install_panic_hook();
    let mut guard = TerminalGuard::enter()?;
    let mut ui = UiState::default();
    let mut last_tick = Instant::now();

    loop {
        guard
            .terminal
            .draw(|f| render_workspace(f, &engine, &ui))?;

        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if ui.manual_open {
                    match key.code {
                        KeyCode::Esc | KeyCode::Char('?') => ui.manual_open = false,
                        KeyCode::Backspace => {
                            ui.manual_query.pop();
                        }
                        KeyCode::Char(c) => ui.manual_query.push(c),
                        _ => {}
                    }
                    continue;
                }

                if engine.cti == CtiState::ShiftEnded {
                    match key.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Char('1') => {
                            update_banner(&mut ui, engine.apply(SimAction::SpendSkillPoint(Skill::Tech)));
                        }
                        KeyCode::Char('2') => {
                            update_banner(&mut ui, engine.apply(SimAction::SpendSkillPoint(Skill::Empathy)));
                        }
                        KeyCode::Char('3') => {
                            update_banner(&mut ui, engine.apply(SimAction::SpendSkillPoint(Skill::Bureaucracy)));
                        }
                        KeyCode::Enter => {
                            let _ = save_career(
                                &save_path,
                                &SaveFile {
                                    schema_version: CURRENT_SCHEMA_VERSION,
                                    seed,
                                    profile: engine.profile.clone(),
                                    pending_consequences: engine.pending_consequences.clone(),
                                },
                            );
                            let (nq, nz) = build_shift_queue(
                                engine.profile.rank,
                                engine.profile.shift_number + 1,
                                seed,
                                6,
                            );
                            engine.start_next_shift(nq, nz);
                            ui.status_banner = format!(
                                "Shift {} Started | Rank: {}",
                                engine.profile.shift_number,
                                engine.profile.rank.label()
                            );
                        }
                        _ => {}
                    }
                    continue;
                }

                if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Cli {
                    match key.code {
                        KeyCode::Esc => ui.focus = FocusPane::CallOrAcw,
                        KeyCode::Tab => {
                            const CMDS: &[&str] = &[
                                "help",
                                "clear",
                                "ping 8.8.8.8",
                                "nslookup sabanet.ir",
                                "mtu-probe 4.2.2.4",
                                "mtr --report 8.8.8.8",
                                "sip-check",
                                "mikrotik ppp active",
                                "bgp summary",
                            ];
                            if let Some(hit) = CMDS.iter().find(|c| c.starts_with(&ui.cli_input)) {
                                ui.cli_input = (*hit).to_string();
                            }
                        }
                        KeyCode::Enter => {
                            let cmd = std::mem::take(&mut ui.cli_input);
                            if !cmd.trim().is_empty() {
                                ui.cli_history.push(cmd.clone());
                                ui.cli_hist_pos = None;
                                match engine.apply(SimAction::RunCli(cmd)) {
                                    Ok(_) => ui.status_banner = "CLI executed".into(),
                                    Err(e) => ui.status_banner = e.to_string(),
                                }
                            }
                        }
                        KeyCode::Backspace => {
                            ui.cli_input.pop();
                        }
                        KeyCode::Up => {
                            if !ui.cli_history.is_empty() {
                                let idx = ui
                                    .cli_hist_pos
                                    .map(|i| i.saturating_sub(1))
                                    .unwrap_or(ui.cli_history.len() - 1);
                                ui.cli_hist_pos = Some(idx);
                                ui.cli_input = ui.cli_history[idx].clone();
                            }
                        }
                        KeyCode::Char(c) => ui.cli_input.push(c),
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('?') => ui.manual_open = true,
                    KeyCode::Char('1') => ui.tab = PortalTab::Crm,
                    KeyCode::Char('2') => ui.tab = PortalTab::Ibsng,
                    KeyCode::Char('3') => {
                        ui.tab = PortalTab::Nms;
                        let _ = engine.apply(SimAction::InspectLineMetrics);
                        let _ = engine.apply(SimAction::InspectOpticalMetrics);
                    }
                    KeyCode::Char('4') => ui.tab = PortalTab::AcsCpe,
                    KeyCode::Char('5') => {
                        ui.tab = PortalTab::Cli;
                        ui.focus = FocusPane::Portal;
                    }
                    KeyCode::Char('6') => ui.tab = PortalTab::Zabbix,
                    KeyCode::Tab => {
                        if engine.cti == CtiState::AcwWrapUp && ui.focus == FocusPane::CallOrAcw {
                            ui.acw_form.field_idx = (ui.acw_form.field_idx + 1) % 4;
                        } else {
                            ui.focus = match ui.focus {
                                FocusPane::CallOrAcw => FocusPane::Portal,
                                FocusPane::Portal => FocusPane::CallOrAcw,
                            };
                        }
                    }
                    KeyCode::Char('a') => {
                        let res = if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Zabbix {
                            engine
                                .zabbix
                                .get(ui.zabbix_cursor)
                                .map(|z| z.id.clone())
                                .ok_or_else(|| crate::sim::models::ActionError::ActionNotApplicable("No alert".into()))
                                .and_then(|id| engine.apply(SimAction::AckZabbix(id)))
                        } else {
                            engine.apply(SimAction::Answer)
                        };
                        update_banner(&mut ui, res);
                    }
                    KeyCode::Char('h') => update_banner(&mut ui, engine.apply(SimAction::ToggleHold)),
                    KeyCode::Char('x') => update_banner(&mut ui, engine.apply(SimAction::Hangup)),
                    KeyCode::Char('t') => update_banner(&mut ui, engine.apply(SimAction::Transfer)),
                    KeyCode::Char('b') => {
                        let act = if matches!(engine.cti, CtiState::Break(_)) {
                            SimAction::EndBreak
                        } else {
                            SimAction::TakeBreak(BreakKind::Tea)
                        };
                        update_banner(&mut ui, engine.apply(act));
                    }
                    KeyCode::Char('v') => update_banner(&mut ui, engine.apply(SimAction::SelectDialogue(0))),
                    KeyCode::Up => {
                        if let Some(c) = &engine.active_call {
                            if !c.available_options.is_empty() {
                                ui.dialogue_cursor = ui.dialogue_cursor.saturating_sub(1);
                            }
                        }
                    }
                    KeyCode::Down => {
                        if let Some(c) = &engine.active_call {
                            if ui.dialogue_cursor + 1 < c.available_options.len() {
                                ui.dialogue_cursor += 1;
                            }
                        }
                    }
                    KeyCode::Char(' ') if engine.cti == CtiState::AcwWrapUp => match ui.acw_form.field_idx {
                        0 => ui.acw_form.next_category(),
                        1 => ui.acw_form.next_root_cause(),
                        2 => ui.acw_form.next_disposition(),
                        _ => {}
                    },
                    KeyCode::Enter => {
                        if engine.cti == CtiState::AcwWrapUp {
                            let linked = engine.active_call.as_ref().and_then(|c| c.linked_zabbix_id.clone());
                            let sub = ui.acw_form.to_submission(linked);
                            let res = engine.apply(SimAction::SubmitAcw(sub));
                            update_banner(&mut ui, res);
                            if engine.cti == CtiState::ShiftEnded {
                                let _ = save_career(
                                    &save_path,
                                    &SaveFile {
                                        schema_version: CURRENT_SCHEMA_VERSION,
                                        seed,
                                        profile: engine.profile.clone(),
                                        pending_consequences: engine.pending_consequences.clone(),
                                    },
                                );
                                ui.status_banner = "Shift Complete — spend skill points [1-3] or press [Enter] for next shift".into();
                            }
                        } else if engine.cti == CtiState::Talking {
                            let res = engine.apply(SimAction::SelectDialogue(ui.dialogue_cursor));
                            update_banner(&mut ui, res);
                        }
                    }
                    KeyCode::Char('s') if ui.tab == PortalTab::Ibsng => {
                        ui.ibsng_subtab = match ui.ibsng_subtab {
                            IbsngSubTab::UserInfo => IbsngSubTab::OnlineUsers,
                            IbsngSubTab::OnlineUsers => IbsngSubTab::ConnectionLogs,
                            IbsngSubTab::ConnectionLogs => IbsngSubTab::UserInfo,
                        };
                    }
                    KeyCode::Char('k') if ui.tab == PortalTab::Ibsng => {
                        update_banner(&mut ui, engine.apply(SimAction::IbsngKillSession));
                    }
                    KeyCode::Char('c') if ui.tab == PortalTab::Ibsng => {
                        update_banner(&mut ui, engine.apply(SimAction::IbsngClearGhostLock));
                    }
                    KeyCode::Char('m') if ui.tab == PortalTab::Ibsng => {
                        update_banner(&mut ui, engine.apply(SimAction::IbsngClearMacBind));
                    }
                    KeyCode::Char('r') if ui.tab == PortalTab::Nms => {
                        update_banner(&mut ui, engine.apply(SimAction::NmsPortReset));
                    }
                    KeyCode::Char('f') if ui.tab == PortalTab::Nms => {
                        update_banner(&mut ui, engine.apply(SimAction::NmsSwitchProfile(DslProfile::FastPath)));
                    }
                    KeyCode::Char('i') if ui.tab == PortalTab::Nms => {
                        update_banner(&mut ui, engine.apply(SimAction::NmsSwitchProfile(DslProfile::Interleaved)));
                    }
                    KeyCode::Char('l') if ui.tab == PortalTab::Nms => {
                        update_banner(&mut ui, engine.apply(SimAction::InspectLineMetrics));
                    }
                    KeyCode::Char('p') if ui.tab == PortalTab::AcsCpe => {
                        update_banner(&mut ui, engine.apply(SimAction::Tr069Ping));
                    }
                    KeyCode::Char('r') if ui.tab == PortalTab::AcsCpe => {
                        update_banner(&mut ui, engine.apply(SimAction::Tr069Reboot));
                    }
                    KeyCode::Char('l') if ui.tab == PortalTab::Zabbix => {
                        if let Some(id) = engine.zabbix.get(ui.zabbix_cursor).map(|z| z.id.clone()) {
                            update_banner(&mut ui, engine.apply(SimAction::LinkZabbixIncident(id)));
                        }
                    }
                    _ => {}
                }
            }
        }

        if last_tick.elapsed() >= Duration::from_secs(1) {
            last_tick = Instant::now();
            let _ = engine.apply(SimAction::Tick {
                paused: ui.manual_open,
            });
        }
    }

    Ok(())
}

fn update_banner(ui: &mut UiState, res: Result<Vec<SimEvent>, crate::sim::models::ActionError>) {
    match res {
        Ok(evs) => {
            if let Some(last) = evs.last() {
                ui.status_banner = format!("{last:?}");
            }
        }
        Err(err) => {
            ui.status_banner = format!("ALERT: {err}");
        }
    }
}
```

Update `src/main.rs`:
```rust
use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::save::{default_save_path, load_career};
use isp_support_mini_game::sim::ShiftEngine;
use isp_support_mini_game::sim::models::AgentProfile;
use isp_support_mini_game::tui::run_tui_app;
use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut seed: u64 = 20261129;
    let mut new_career = false;
    let mut save_path = default_save_path();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--new-career" => new_career = true,
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(seed);
                i += 1;
            }
            "--save-path" if i + 1 < args.len() => {
                save_path = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let (profile, pending, effective_seed) = if new_career {
        (AgentProfile::new(), vec![], seed)
    } else {
        match load_career(&save_path) {
            Ok(Some(save)) => (save.profile, save.pending_consequences, save.seed),
            Ok(None) => (AgentProfile::new(), vec![], seed),
            Err(e) => {
                eprintln!("Warning: {e}; starting fresh career.");
                (AgentProfile::new(), vec![], seed)
            }
        }
    };

    let (queue, zabbix) = build_shift_queue(profile.rank, profile.shift_number, effective_seed, 6);
    let engine = ShiftEngine::new(profile, queue, zabbix, pending);
    run_tui_app(engine, save_path, effective_seed)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test tui::views::tests`
Expected: PASS (1 passed) and `cargo check --bin isp-support-mini-game` compiles cleanly.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/tui/
git commit -m "feat(tui): add all workstation portals, CLI tab, Field Manual, and event loop"
```

---

### Task 10: Headless Multi-Shift Integration & TUI Snapshot Verification

**Files:**
- Create: `tests/career_integration.rs`
- Create: `tests/tui_render.rs`

**Interfaces:**
- Consumes: `isp_support_mini_game::{content, save, sim, tui}`
- Produces: Comprehensive end-to-end integration tests verifying Rank promotion, delayed consequences, Zabbix correlation, save/load round-trips, and full `TestBackend` UI snapshots across all 6 tabs, ACW, and Field Manual.

- [ ] **Step 1: Write failing integration tests in `tests/career_integration.rs` and `tests/tui_render.rs`**

Create `tests/career_integration.rs`:
```rust
use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::save::{CURRENT_SCHEMA_VERSION, SaveFile, load_career, save_career};
use isp_support_mini_game::sim::models::{
    AgentProfile, Cra195Risk, CtiState, GroundTruthFault, Rank, TicketCategory,
};
use isp_support_mini_game::sim::resolution::expected_solution;
use isp_support_mini_game::sim::state_machine::AcwSubmission;
use isp_support_mini_game::sim::{ShiftEngine, SimAction};

#[test]
fn multi_shift_career_resolves_cases_promotes_and_roundtrips_save() {
    let profile = AgentProfile::new();
    let (queue, zabbix) = build_shift_queue(profile.rank, 1, 777, 4);
    let mut engine = ShiftEngine::new(profile, queue, zabbix, vec![]);

    for _ in 0..4 {
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::SelectDialogue(0)).unwrap();

        let truth = engine.active_call.as_ref().unwrap().truth.clone();
        match truth {
            GroundTruthFault::GhostSessionLock => {
                engine.apply(SimAction::IbsngClearGhostLock).unwrap();
            }
            GroundTruthFault::HomeSplitterOrPosNoise => {
                engine.apply(SimAction::SelectDialogue(3)).unwrap();
            }
            _ => {}
        }

        let (cause, disp) = expected_solution(&truth);
        engine.apply(SimAction::Hangup).unwrap();
        engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::PhysicalLine,
                root_cause: cause,
                disposition: disp,
                linked_zabbix_id: None,
                note: "Verified caller and resolved per Sabanet SOP".into(),
            }))
            .unwrap();
    }

    assert_eq!(engine.cti, CtiState::ShiftEnded);
    assert_eq!(engine.kpis.fcr_count, 4);
    assert!(engine.profile.xp >= 200);
    assert_eq!(engine.profile.rank, Rank::Tier1);
    assert_eq!(engine.profile.cra_195_risk, Cra195Risk::Low);

    let tmp = std::env::temp_dir().join("sabanet_it_save.json");
    let save = SaveFile {
        schema_version: CURRENT_SCHEMA_VERSION,
        seed: 777,
        profile: engine.profile.clone(),
        pending_consequences: engine.pending_consequences.clone(),
    };
    save_career(&tmp, &save).unwrap();
    let restored = load_career(&tmp).unwrap().unwrap();
    assert_eq!(restored.profile.rank, Rank::Tier1);
    let _ = std::fs::remove_file(&tmp);
}
```

Create `tests/tui_render.rs`:
```rust
use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::sim::models::{AgentProfile, Rank};
use isp_support_mini_game::sim::{ShiftEngine, SimAction};
use isp_support_mini_game::tui::app::{PortalTab, UiState};
use isp_support_mini_game::tui::views::render_workspace;
use ratatui::{Terminal, backend::TestBackend};

#[test]
fn renders_all_six_portal_tabs_acw_and_manual_at_100x30_without_panic() {
    let (queue, zabbix) = build_shift_queue(Rank::NocEnterprise, 9, 123, 2);
    let mut engine = ShiftEngine::new(AgentProfile::new(), queue, zabbix, vec![]);
    engine.apply(SimAction::Tick { paused: false }).unwrap();
    engine.apply(SimAction::Answer).unwrap();

    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiState::default();

    for tab in PortalTab::all() {
        ui.tab = tab;
        terminal.draw(|f| render_workspace(f, &engine, &ui)).unwrap();
    }

    ui.manual_open = true;
    ui.manual_query = "SNR".into();
    terminal.draw(|f| render_workspace(f, &engine, &ui)).unwrap();
    ui.manual_open = false;

    engine.apply(SimAction::Hangup).unwrap();
    terminal.draw(|f| render_workspace(f, &engine, &ui)).unwrap();
}
```

- [ ] **Step 2: Run full test suite**

Run: `cargo test`
Expected: PASS across all unit tests and integration tests (`tests/career_integration.rs` and `tests/tui_render.rs`).

- [ ] **Step 3: Check release/debug build & lint cleanliness**

Run: `cargo clippy --all-targets`
Expected: Zero warnings / clean compile.

- [ ] **Step 4: Commit integration tests**

```bash
git add tests/career_integration.rs tests/tui_render.rs
git commit -m "test: add headless multi-shift career integration and TUI snapshot tests"
```
