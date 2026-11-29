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

/// Renders the right-hand Sabanet workstation tab bar and active portal view.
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
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Sabanet Workstation"),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );
    f.render_widget(tabs, chunks[0]);

    let border = if ui.focus == FocusPane::Portal {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let Some(call) = &engine.active_call else {
        match ui.tab {
            PortalTab::Zabbix => render_zabbix(f, chunks[1], engine, ui, border),
            PortalTab::Cli => super::cli_tab::render_cli_tab(f, chunks[1], engine, ui, border),
            _ => {
                f.render_widget(
                    Paragraph::new("No active subscriber loaded.")
                        .block(Block::default().borders(Borders::ALL).border_style(border)),
                    chunks[1],
                );
            }
        }
        return;
    };

    match ui.tab {
        PortalTab::Crm => {
            let sub = &call.subscriber;
            let lines = vec![
                Line::from(format!(
                    "Subscriber ID : {} | Owner: {} (NID *{})",
                    sub.subscriber_id, sub.owner_name, sub.national_id_last4
                )),
                Line::from(format!(
                    "Line / Mobile : {} / {} | Shahkar: {}",
                    sub.service_line, sub.registered_mobile, sub.shahkar_verified
                )),
                Line::from(format!(
                    "Region / Plan : {} | {} ({:?})",
                    sub.city_region, sub.plan_name, sub.service_tech
                )),
                Line::from(format!(
                    "Account State : {:?} | Days Left: {} | 195 Warn: {}",
                    sub.status, sub.days_left, sub.has_active_195_warning
                )),
                Line::from(format!(
                    "Traffic Left  : Intl {:.1} GB | Domestic {:.1} GB",
                    sub.intl_gb_left, sub.dom_gb_left
                )),
                Line::from(format!("Topology      : {:?}", sub.topology)),
                Line::from(format!("Prior Tickets : {}", sub.prior_tickets.join(" ; "))),
            ];
            f.render_widget(
                Paragraph::new(lines).wrap(Wrap { trim: false }).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(border)
                        .title("CRM / ecare.sabanet.ir"),
                ),
                chunks[1],
            );
        }
        PortalTab::Ibsng => {
            let ib = &call.ibsng;
            let mut lines = vec![
                Line::from(Span::styled(
                    format!(
                        "IBSng [{:?}] | [s] Switch Sub-Tab | [k] Kill | [c] Clear Ghost | [m] Clear MAC",
                        ui.ibsng_subtab
                    ),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];
            match ui.ibsng_subtab {
                IbsngSubTab::UserInfo => {
                    lines.push(Line::from(format!(
                        "User ID: {} | Username: {} | Group: {}",
                        ib.user_id, ib.username, ib.group
                    )));
                    lines.push(Line::from(format!(
                        "Remaining GB: {:.1} | Locked: {} | MAC Bind: {:?} | Static IP: {:?}",
                        ib.remaining_gb, ib.locked, ib.mac_bound, ib.static_ip
                    )));
                }
                IbsngSubTab::OnlineUsers => {
                    if let Some(s) = &ib.active_session {
                        lines.push(Line::from(
                            "UserID | Username    | NAS IP      | Remote IP    | Login    | GhostLock",
                        ));
                        lines.push(Line::from(format!(
                            "{:<6} | {:<11} | {:<11} | {:<12} | {:<8} | {}",
                            ib.user_id,
                            s.username,
                            s.nas_ip,
                            s.remote_ip,
                            s.login_time,
                            s.is_ghost_lock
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
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(border)
                            .title("IBSng AAA Admin"),
                    ),
                chunks[1],
            );
        }
        PortalTab::Nms => {
            let mut lines: Vec<Line> = format_huawei_nms(&call.nms, &call.subscriber.topology)
                .into_iter()
                .map(Line::from)
                .collect();
            lines.push(Line::from(""));
            lines.push(Line::from(
                "Actions: [r] Port Reset | [f] Fast Path | [i] Interleaved / Stable Cap | [l] Mark Line Inspected",
            ));
            f.render_widget(
                Paragraph::new(lines).wrap(Wrap { trim: false }).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(border)
                        .title("Huawei Access NMS"),
                ),
                chunks[1],
            );
        }
        PortalTab::AcsCpe => {
            let cpe_hint = match call.cpe.model {
                CpeModel::TpLinkW8961N => {
                    "192.168.1.1 -> Interface Setup > Internet | Status > Device Info (No SIP ALG GUI toggle)"
                }
                CpeModel::TpLinkW9970 => {
                    "192.168.1.1 -> Advanced > Status > DSL Status | NAT Forwarding > ALG"
                }
                CpeModel::HuaweiHg8245H => {
                    "192.168.100.1 -> Status > Optical Information | WAN Information"
                }
                CpeModel::HuaweiB612 => "192.168.8.1 -> Advanced > System > Device Information",
            };
            let lines = vec![
                Line::from(format!(
                    "GenieACS Last Inform: {} mins ago | Uptime: {}s | FW: {}",
                    call.tr069.last_inform_mins_ago, call.tr069.uptime_secs, call.tr069.firmware
                )),
                Line::from(format!(
                    "WANPPPConnection.ExternalIPAddress: {} | Hosts: {}",
                    call.tr069.external_ip, call.tr069.connected_hosts
                )),
                Line::from(format!(
                    "Last IPPingDiagnostics: loss={:?}% avg={:?}ms",
                    call.tr069.last_ping_loss_pct, call.tr069.last_ping_avg_ms
                )),
                Line::from("ACS Actions: [p] Run IPPingDiagnostics | [r] Remote Reboot"),
                Line::from(""),
                Line::from(Span::styled(
                    "Customer CPE Coach Mirror:",
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(format!("Model: {:?} | Path: {}", call.cpe.model, cpe_hint)),
                Line::from(format!(
                    "WAN: {} | VPI/VCI: {:?} | MTU: {} | SIP ALG: {} | VPN: {}",
                    call.cpe.wan_mode,
                    call.cpe.vpi_vci,
                    call.cpe.mtu,
                    call.cpe.sip_alg_enabled,
                    call.cpe.vpn_active
                )),
            ];
            f.render_widget(
                Paragraph::new(lines).wrap(Wrap { trim: false }).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(border)
                        .title("TR-069 / ACS & CPE Mirror"),
                ),
                chunks[1],
            );
        }
        PortalTab::Cli => super::cli_tab::render_cli_tab(f, chunks[1], engine, ui, border),
        PortalTab::Zabbix => render_zabbix(f, chunks[1], engine, ui, border),
    }
}

fn render_zabbix(f: &mut Frame, area: Rect, engine: &ShiftEngine, ui: &UiState, border: Style) {
    let mut lines = vec![Line::from(
        "Severity  | Host            | Problem                              | Dur  | Ack",
    )];
    for (idx, z) in engine.zabbix.iter().enumerate() {
        let marker = if idx == ui.zabbix_cursor { ">" } else { " " };
        lines.push(Line::from(format!(
            "{marker}{:<8?} | {:<15} | {:<36} | {:>3}m | {}",
            z.severity,
            z.host,
            z.problem,
            z.duration_mins,
            if z.acked { "Yes" } else { "No" }
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        "Actions: [a] Ack Selected | [l] Link Active Call to Selected Problem",
    ));
    f.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border)
                .title("Zabbix NOC Problems"),
        ),
        area,
    );
}
