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
        (self.fcr_count * 100)
            .checked_div(self.calls_handled)
            .unwrap_or(100)
    }

    pub fn avg_aht_secs(&self) -> u64 {
        self.total_handle_secs
            .checked_div(self.calls_handled as u64)
            .unwrap_or(0)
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

#[derive(Debug, Clone, PartialEq)]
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

    #[test]
    fn shift_kpis_handle_zero_and_nonzero_counts() {
        let empty = ShiftKpis::default();
        assert_eq!(empty.fcr_percent(), 100);
        assert_eq!(empty.avg_aht_secs(), 0);
        assert_eq!(empty.avg_csat(), 5.0);

        let populated = ShiftKpis {
            calls_handled: 4,
            total_handle_secs: 420,
            fcr_count: 3,
            qa_score: 90,
            csat_sum: 18.0,
            csat_count: 4,
        };
        assert_eq!(populated.fcr_percent(), 75);
        assert_eq!(populated.avg_aht_secs(), 105);
        assert_eq!(populated.avg_csat(), 4.5);
    }

    #[test]
    fn rank_progression_and_top_rank_gate() {
        assert_eq!(Rank::Trainee.next(), Some(Rank::Tier1));
        assert_eq!(Rank::Tier1.next(), Some(Rank::Tier2));
        assert_eq!(Rank::Tier2.next(), Some(Rank::NocEnterprise));
        assert_eq!(Rank::NocEnterprise.next(), None);
        assert_eq!(Rank::NocEnterprise.promotion_gate(), None);

        let mut profile = AgentProfile::new();
        profile.rank = Rank::NocEnterprise;
        profile.xp = 9999;
        let kpis = ShiftKpis {
            calls_handled: 10,
            total_handle_secs: 1000,
            fcr_count: 10,
            qa_score: 100,
            csat_sum: 50.0,
            csat_count: 10,
        };
        assert_eq!(profile.eligible_promotion(&kpis), None);
    }
}
