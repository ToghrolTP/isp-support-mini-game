use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

const ENTRIES: &[(&str, &str)] = &[
    (
        "PPPoE / VPI / VCI",
        "Sabanet ADSL2+: PPPoE, VPI=0, VCI=35, MTU=1492 (1480 fallback).",
    ),
    (
        "Error 691 / IBSng",
        "Wrong password, expired quota (Credit finished), or Ghost Lock (Simultaneous). Use Clear for Ghost Lock; Kill drops active NAS.",
    ),
    (
        "ADSL SNR & Attenuation",
        "SNR >10 dB normal, <6 dB drops. Attenuation <40 dB normal, >55 dB severe. Test Direct Main-Jack before Mokhaberat ticket.",
    ),
    (
        "SabaFiber GPON",
        "ONT Rx -8..-27 dBm healthy (<-28 critical). Last down cause: dying-gasp=power out, los/losi=fiber cut/unplugged, lofi=bad splice.",
    ),
    (
        "TD-LTE Metrics",
        "RSRP >-90 good / <-110 dead. SINR >13 good / <0 critical. Good RSRP + bad SINR = multipath/interference.",
    ),
    (
        "VoIP (Sabafon/Sabatel)",
        "One-Way Audio is usually SIP ALG enabled on CPE (disable under NAT > ALG). TD-W8961N lacks GUI toggle.",
    ),
    (
        "MTR Interpretation",
        "Intermediate hop Loss% with 0.0% at final hop = core ICMP rate limiting (healthy!). Only persistent final-hop loss is real.",
    ),
    (
        "20117 vs Mokhaberat MDF",
        "Dead landline dialtone goes to Mokhaberat 20117. High CRC/low SNR after Direct Main-Jack + Port Reset goes to MDF ticket.",
    ),
    (
        "Port Release & 195",
        "Sabanet SLA for Port Release (De-ranje) is 24 business hours; delays escalate to CRA 195 regulatory audits.",
    ),
];

/// Renders the searchable Sabanet Field Manual overlay while the shift simulation is paused.
pub fn render_manual_modal(f: &mut Frame, area: Rect, query: &str, scroll: u16) {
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
            format!(
                "Sabanet Field Manual (Paused) | Filter: {}_   [Up/Down:Scroll | Esc/?:Close]",
                query
            ),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];
    for (title, body) in ENTRIES {
        if q.is_empty() || title.to_lowercase().contains(&q) || body.to_lowercase().contains(&q) {
            lines.push(Line::from(Span::styled(
                *title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(format!("  {body}")));
        }
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0))
            .block(Block::default().borders(Borders::ALL).title("Field Manual")),
        popup,
    );
}

#[cfg(test)]
mod tests {
    use super::ENTRIES;

    #[test]
    fn manual_entries_contain_only_ascii_english() {
        for (title, body) in ENTRIES {
            assert!(title.is_ascii(), "Non-ASCII title: {title}");
            assert!(body.is_ascii(), "Non-ASCII body: {body}");
        }
    }
}
