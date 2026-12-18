//! README screenshots (cargo feature `screenshots`): drives the real UI and core from a script
//! instead of the keyboard, and saves screens as HTML (render to PNG with a headless browser).
//!
//! Script, one step per line (`#` comments):
//!   type <text>          type text into the input
//!   key <name>           enter, esc, f2, f3, up, down, alt+up, alt+down, shift+left, shift+right, ctrl+o, or a character
//!   wait idle|approval|job-done|tool <name> [secs]   pump events until that happens (default 600 s)
//!   snap <file.html>     save the screen
//!   sleep <ms>           pump events for a while

use crate::app::App;
use crossterm::event::{Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use ql_core::{AgentState, CoreHandle, Event};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use std::time::{Duration, Instant};

pub async fn run(
    mut core: CoreHandle,
    model: String,
    provider: String,
    mut approvals: Option<tokio::sync::mpsc::UnboundedReceiver<ql_core::safety::ApprovalRequest>>,
    script: &str,
    title: &str,
) -> anyhow::Result<()> {
    let (w, h) = std::env::var("KISSLAKE_SHOT_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
        .unwrap_or((120u16, 36u16));
    let mut term = Terminal::new(TestBackend::new(w, h))?;
    let mut app = App::new(core.commands.clone(), model, provider);
    app.picker = Some(ratatui_image::picker::Picker::halfblocks());
    let mut idle_now = true;
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        eprintln!("shot: {line}");
        match cmd {
            "type" => {
                for c in arg.chars() {
                    app.on_term(key(KeyCode::Char(c), KeyModifiers::NONE));
                }
            }
            "key" => app.on_term(named_key(arg)?),
            "sleep" => {
                pump(&mut app, &mut core, &mut approvals, &mut idle_now, Duration::from_millis(arg.parse()?), |_, _| false).await;
            }
            "wait" => {
                let mut parts = arg.split_whitespace();
                let what = parts.next().unwrap_or("idle").to_string();
                let name = if what == "tool" { parts.next().unwrap_or("").to_string() } else { String::new() };
                let secs: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(600);
                // Already busy when the wait starts: the next Idle ends it.
                let mut busy_seen = !idle_now;
                let hit = pump(&mut app, &mut core, &mut approvals, &mut idle_now, Duration::from_secs(secs), |ev, approval| match what.as_str() {
                    "approval" => approval,
                    "idle" => {
                        if matches!(ev, Some(Event::State(s)) if *s != AgentState::Idle) {
                            busy_seen = true;
                        }
                        busy_seen && matches!(ev, Some(Event::State(AgentState::Idle)))
                    }
                    "job-done" => matches!(ev, Some(Event::JobUpdate(j)) if matches!(j.status, ql_core::jobs::JobStatus::Done(_))),
                    "tool" => matches!(ev, Some(Event::ToolStarted { name: n, .. }) if *n == name),
                    _ => false,
                })
                .await;
                if !hit {
                    anyhow::bail!("timed out: {line}");
                }
            }
            "snap" => {
                app.on_tick();
                term.draw(|f| app.draw(f))?;
                std::fs::write(arg, html(term.backend().buffer(), title))?;
            }
            other => anyhow::bail!("unknown step: {other}"),
        }
    }
    let _ = core.commands.send(ql_core::Command::Shutdown);
    let _ = tokio::time::timeout(Duration::from_secs(5), &mut core.task).await;
    Ok(())
}

/// Feeds core events and approval requests to the app until `done` says so or time runs out.
async fn pump(
    app: &mut App,
    core: &mut CoreHandle,
    approvals: &mut Option<tokio::sync::mpsc::UnboundedReceiver<ql_core::safety::ApprovalRequest>>,
    idle_now: &mut bool,
    limit: Duration,
    mut done: impl FnMut(Option<&Event>, bool) -> bool,
) -> bool {
    let end = Instant::now() + limit;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        tokio::select! {
            ev = core.events.recv() => {
                let Some(ev) = ev else { return false };
                if let Event::State(st) = &ev {
                    *idle_now = *st == AgentState::Idle;
                }
                let hit = done(Some(&ev), false);
                app.on_core(ev);
                if hit { return true; }
            }
            Some(req) = async { match approvals.as_mut() { Some(rx) => rx.recv().await, None => std::future::pending().await } } => {
                app.push_approval(req);
                if done(None, true) { return true; }
            }
            _ = tokio::time::sleep(left.min(Duration::from_millis(90))) => app.on_tick(),
        }
    }
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> TermEvent {
    TermEvent::Key(KeyEvent { code, modifiers, kind: KeyEventKind::Press, state: KeyEventState::NONE })
}

fn named_key(name: &str) -> anyhow::Result<TermEvent> {
    let (m, k) = match name.split_once('+') {
        Some(("alt", k)) => (KeyModifiers::ALT, k),
        Some(("shift", k)) => (KeyModifiers::SHIFT, k),
        Some(("ctrl", k)) => (KeyModifiers::CONTROL, k),
        _ => (KeyModifiers::NONE, name),
    };
    let code = match k {
        "enter" => KeyCode::Enter,
        "esc" => KeyCode::Esc,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pgup" => KeyCode::PageUp,
        "pgdn" => KeyCode::PageDown,
        f if f.starts_with('f') && f.len() > 1 => KeyCode::F(f[1..].parse()?),
        c if c.chars().count() == 1 => KeyCode::Char(c.chars().next().unwrap()),
        other => anyhow::bail!("unknown key: {other}"),
    };
    Ok(key(code, m))
}

const BG: &str = "#1e2128";
const FG: &str = "#d4d8df";

fn css(c: Color, fallback: &str) -> String {
    match c {
        Color::Reset => fallback.into(),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        Color::Black => "#1e2128".into(),
        Color::Red | Color::LightRed => "#e06c75".into(),
        Color::Green | Color::LightGreen => "#98c379".into(),
        Color::Yellow | Color::LightYellow => "#e5c07b".into(),
        Color::Blue | Color::LightBlue => "#61afef".into(),
        Color::Magenta | Color::LightMagenta => "#c678dd".into(),
        Color::Cyan | Color::LightCyan => "#56b6c2".into(),
        Color::Gray => "#abb2bf".into(),
        Color::DarkGray => "#5c6370".into(),
        Color::White => "#ffffff".into(),
        Color::Indexed(_) => fallback.into(),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The screen as an HTML page: a window with a title bar around the terminal cells.
pub fn html(buf: &Buffer, title: &str) -> String {
    let mut rows = String::new();
    for y in 0..buf.area.height {
        let mut line = String::new();
        let mut cur: Option<String> = None;
        let mut text = String::new();
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            if c.symbol().is_empty() {
                continue;
            }
            let (mut fg, mut bg) = (css(c.fg, FG), css(c.bg, "transparent"));
            if c.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
                if fg == "transparent" {
                    fg = BG.into();
                }
            }
            let mut st = format!("color:{fg};background:{bg}");
            if c.modifier.contains(Modifier::BOLD) {
                st.push_str(";font-weight:bold");
            }
            if c.modifier.contains(Modifier::ITALIC) {
                st.push_str(";font-style:italic");
            }
            if c.modifier.contains(Modifier::DIM) {
                st.push_str(";opacity:.6");
            }
            if c.modifier.contains(Modifier::UNDERLINED) {
                st.push_str(";text-decoration:underline");
            }
            if cur.as_deref() != Some(&st) {
                if let Some(prev) = cur.take() {
                    line.push_str(&format!("<span style=\"{prev}\">{}</span>", esc(&text)));
                }
                text.clear();
                cur = Some(st);
            }
            if matches!(c.symbol(), "▀" | "▄") {
                // Half-block pixels: draw both halves as boxes, so rows touch despite the line height.
                if let Some(prev) = cur.take() {
                    line.push_str(&format!("<span style=\"{prev}\">{}</span>", esc(&text)));
                }
                text.clear();
                let (top, bottom) = if c.symbol() == "▀" { (css(c.fg, FG), css(c.bg, BG)) } else { (css(c.bg, BG), css(c.fg, FG)) };
                line.push_str(&format!(
                    "<span style=\"display:inline-block;width:1ch;height:1.3em;vertical-align:top;background:linear-gradient({top} 50%,{bottom} 50%)\"></span>"
                ));
                continue;
            }
            text.push_str(c.symbol());
        }
        if let Some(prev) = cur {
            line.push_str(&format!("<span style=\"{prev}\">{}</span>", esc(&text)));
        }
        rows.push_str(&line);
        rows.push('\n');
    }
    format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><style>
html,body{{margin:0;background:#111318}}
.win{{display:inline-block;margin:28px;background:{BG};border-radius:12px;box-shadow:0 10px 40px #000a;overflow:hidden}}
.bar{{height:34px;display:flex;align-items:center;gap:8px;padding:0 14px;background:#2a2e37;font:13px system-ui,sans-serif;color:#9aa1ad}}
.dot{{width:12px;height:12px;border-radius:50%}}
.t{{margin-left:10px}}
pre span{{display:inline-block;height:1.3em;vertical-align:top}}
pre{{margin:0;padding:14px 18px;font:15px/1.3 "Cascadia Mono","DejaVu Sans Mono",Consolas,monospace;color:{FG};width:{w}ch}}
</style></head><body><div class="win"><div class="bar"><span class="dot" style="background:#ff5f57"></span><span class="dot" style="background:#febc2e"></span><span class="dot" style="background:#28c840"></span><span class="t">{t}</span></div><pre>{rows}</pre></div></body></html>"#,
        w = buf.area.width,
        t = esc(title),
    )
}
