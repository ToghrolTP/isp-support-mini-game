use crate::sim::models::{Disposition, RootCauseCode, TicketCategory};
use crate::sim::state_machine::AcwSubmission;

/// Active keyboard focus pane in the split TUI workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    CallOrAcw,
    Portal,
}

/// Available diagnostic and NOC tabs in the right-hand portal pane.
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
    /// Returns all portal tabs in display order.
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

    /// Returns the short tab bar label with its numeric shortcut.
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

/// Sub-tabs inside the IBSng billing/RADIUS portal view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IbsngSubTab {
    UserInfo,
    OnlineUsers,
    ConnectionLogs,
}

/// Editable After-Call Work wrap-up form state.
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

    /// Advances the selected ticket category, wrapping around.
    pub fn next_category(&mut self) {
        self.category_idx = (self.category_idx + 1) % Self::CATEGORIES.len();
    }

    /// Advances the selected root-cause code, wrapping around.
    pub fn next_root_cause(&mut self) {
        self.cause_idx = (self.cause_idx + 1) % Self::CAUSES.len();
    }

    /// Advances the selected wrap-up disposition, wrapping around.
    pub fn next_disposition(&mut self) {
        self.disposition_idx = (self.disposition_idx + 1) % Self::DISPOSITIONS.len();
    }

    /// Returns the currently selected ticket category.
    pub fn current_category(&self) -> TicketCategory {
        Self::CATEGORIES[self.category_idx]
    }

    /// Returns the currently selected root-cause code.
    pub fn current_cause(&self) -> RootCauseCode {
        Self::CAUSES[self.cause_idx]
    }

    /// Returns the currently selected disposition.
    pub fn current_disposition(&self) -> Disposition {
        Self::DISPOSITIONS[self.disposition_idx]
    }

    /// Converts the form state into an [`AcwSubmission`] payload for the simulation engine.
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

/// Ephemeral TUI presentation state (selection cursors, active pane/tab, CLI buffer, overlays).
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
    pub manual_scroll: u16,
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
            manual_scroll: 0,
            status_banner: "1524 Workstation Online — Wait for ring or press [b] for Tea Break"
                .into(),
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
