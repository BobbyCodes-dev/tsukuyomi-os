use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;

use crate::app::Action;
use crate::launch_external;
use crate::store::privacy_removal::{self, PrivacyRemovalProfile};
use crate::ui::{theme, widgets};

const FIELD_COUNT: usize = 4;
const PRICING_OPTIONS: [&str; 2] = ["Free", "Paid"];

enum Mode {
    List,
    New,
    Walkthrough,
}

// Steps of the manual walkthrough. Every transition requires an explicit
// keypress — nothing here ever opens a URL or changes state on its own.
enum Step {
    Intro,
    ConfirmCheck,
    OptoutIntro,
    ConfirmOptout,
}

pub struct PrivacyRemovalState {
    user_id: i64,
    profiles: Vec<PrivacyRemovalProfile>,
    selected: usize,
    mode: Mode,
    step: Step,
    broker: widgets::TextField,
    check_url: widgets::TextField,
    optout_url: widgets::TextField,
    pricing_idx: usize,
    focus: usize,
    log: widgets::LogPanel,
    status: String,
}

impl PrivacyRemovalState {
    pub fn new(user_id: i64) -> Self {
        let mut log = widgets::LogPanel::new(200);
        log.push("Privacy Removal - Data Broker Opt-Out Walkthrough".to_string());
        log.push("This tool never auto-submits anything.".to_string());
        log.push("CAPTCHA, identity verification, and document uploads always stay manual.".to_string());
        log.push("Press 'n' to add a broker, Enter to start a walkthrough.".to_string());
        let mut state = PrivacyRemovalState {
            user_id,
            profiles: Vec::new(),
            selected: 0,
            mode: Mode::List,
            step: Step::Intro,
            broker: widgets::TextField::new(),
            check_url: widgets::TextField::new(),
            optout_url: widgets::TextField::new(),
            pricing_idx: 0,
            focus: 0,
            log,
            status: String::new(),
        };
        state.refresh();
        if state.profiles.is_empty() {
            state.seed_defaults();
            state.refresh();
        }
        state
    }

    fn refresh(&mut self) {
        match privacy_removal::list_profiles(self.user_id) {
            Ok(profiles) => {
                self.profiles = profiles;
                if self.selected >= self.profiles.len() {
                    self.selected = self.profiles.len().saturating_sub(1);
                }
            }
            Err(e) => self.status = format!("Error loading profiles: {e}"),
        }
    }

    // First-ever use: seed the major US people-search / data-broker sites,
    // ranked most-to-least important (exposure risk / how often removal
    // guides list them first). "Paid" means the site paywalls full reports;
    // "Free" means it shows full details without a subscription. The last
    // three (LexisNexis/Acxiom/Epsilon) are B2B data brokers rather than
    // public search sites, but their opt-outs are free and commonly bundled
    // into removal checklists, so they're kept in as the long tail.
    fn seed_defaults(&mut self) {
        let defaults = [
            ("Whitepages", "https://www.whitepages.com/", "https://www.whitepages.com/suppression-requests", "Paid"),
            ("Spokeo", "https://www.spokeo.com/", "https://www.spokeo.com/optout", "Paid"),
            ("BeenVerified", "https://www.beenverified.com/", "https://www.beenverified.com/f/optout/search", "Paid"),
            ("MyLife", "https://www.mylife.com/", "https://www.mylife.com/privacyrequest", "Paid"),
            ("Intelius", "https://www.intelius.com/", "https://suppression.peopleconnect.us/", "Paid"),
            ("TruthFinder", "https://www.truthfinder.com/", "https://suppression.peopleconnect.us/", "Paid"),
            ("Instant Checkmate", "https://www.instantcheckmate.com/", "https://suppression.peopleconnect.us/", "Paid"),
            ("US Search", "https://www.ussearch.com/", "https://www.ussearch.com/consumer/optout", "Paid"),
            ("PeopleFinders", "https://www.peoplefinders.com/", "https://www.peoplefinders.com/opt-out", "Paid"),
            ("Radaris", "https://radaris.com/", "https://radaris.com/ng/control/privacy", "Paid"),
            ("PeopleLooker", "https://www.peoplelooker.com/", "https://www.beenverified.com/f/optout/search", "Paid"),
            ("CheckPeople", "https://www.checkpeople.com/", "https://www.checkpeople.com/opt-out", "Paid"),
            ("Nuwber", "https://nuwber.com/", "https://nuwber.com/removal/link", "Paid"),
            ("FastPeopleSearch", "https://www.fastpeoplesearch.com/", "https://www.fastpeoplesearch.com/removal", "Free"),
            ("ThatsThem", "https://thatsthem.com/", "https://thatsthem.com/opt-out", "Free"),
            ("USPhoneBook", "https://www.usphonebook.com/", "https://www.usphonebook.com/opt-out", "Free"),
            ("PeekYou", "https://www.peekyou.com/", "https://www.peekyou.com/about/contact/optout", "Free"),
            ("LexisNexis", "https://www.lexisnexis.com/", "https://www.lexisnexis.com/privacy/request-to-opt-out", "Free"),
            ("Acxiom", "https://www.acxiom.com/", "https://www.acxiom.com/optout/", "Free"),
            ("Epsilon", "https://www.epsilon.com/", "mailto:optout@epsilon.com", "Free"),
        ];
        for (broker, check_url, optout_url, pricing) in defaults {
            let _ = privacy_removal::create_profile(self.user_id, broker, check_url, optout_url, pricing);
        }
    }

    fn selected_profile(&self) -> Option<&PrivacyRemovalProfile> {
        self.profiles.get(self.selected)
    }
}

fn field_line(label: &str, value: String, focused: bool) -> Line<'static> {
    let prefix = if focused { "> " } else { "  " };
    let style = if focused { theme::focused_field_style() } else { Style::default() };
    Line::from(vec![Span::styled(format!("{prefix}{label}: "), style), Span::raw(value)])
}

fn start_new(state: &mut PrivacyRemovalState) {
    state.broker = widgets::TextField::new();
    state.check_url = widgets::TextField::new();
    state.optout_url = widgets::TextField::new();
    state.pricing_idx = 0;
    state.focus = 0;
    state.mode = Mode::New;
    state.status.clear();
}

fn save_new(state: &mut PrivacyRemovalState) {
    let broker = state.broker.value.trim().to_string();
    let check_url = state.check_url.value.trim().to_string();
    let optout_url = state.optout_url.value.trim().to_string();
    let pricing = PRICING_OPTIONS[state.pricing_idx];
    if broker.is_empty() || check_url.is_empty() || optout_url.is_empty() {
        state.status = "Broker, check URL, and opt-out URL are all required.".to_string();
        return;
    }
    match privacy_removal::create_profile(state.user_id, &broker, &check_url, &optout_url, pricing) {
        Ok(_) => {
            state.status = "Broker added.".to_string();
            state.mode = Mode::List;
            state.refresh();
        }
        Err(e) => state.status = format!("Error adding broker: {e}"),
    }
}

fn start_walkthrough(state: &mut PrivacyRemovalState) {
    if state.selected_profile().is_none() {
        return;
    }
    state.step = Step::Intro;
    state.mode = Mode::Walkthrough;
    state.status.clear();
}

pub fn draw(frame: &mut Frame, area: Rect, state: &PrivacyRemovalState) {
    let rect = widgets::centered_fixed(100, area.height.min(30), area);
    let block = widgets::form_block("Privacy Removal - Data Broker Opt-Out Walkthrough");
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    match state.mode {
        Mode::List => draw_list(frame, inner, state),
        Mode::New => draw_new(frame, inner, state),
        Mode::Walkthrough => draw_walkthrough(frame, inner, state),
    }
}

fn draw_list(frame: &mut Frame, area: Rect, state: &PrivacyRemovalState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(8), Constraint::Length(2)])
        .split(area);

    let rows: Vec<Row> = state
        .profiles
        .iter()
        .map(|p| Row::new(vec![p.broker.clone(), p.pricing.clone(), p.state.clone(), p.check_url.clone()]))
        .collect();
    let table = Table::new(
        rows,
        [Constraint::Length(20), Constraint::Length(6), Constraint::Length(14), Constraint::Min(30)],
    )
        .header(Row::new(vec!["Broker", "Cost", "State", "Check URL"]).style(theme::title_style()))
        .row_highlight_style(theme::focused_field_style())
        .highlight_symbol("> ")
        .block(widgets::form_block(""));
    let mut table_state =
        TableState::default().with_selected(if state.profiles.is_empty() { None } else { Some(state.selected) });
    frame.render_stateful_widget(table, chunks[0], &mut table_state);

    let visible = chunks[1].height.saturating_sub(2) as usize;
    let all: Vec<Line> = state.log.lines().map(|l| Line::raw(l.clone())).collect();
    let start = all.len().saturating_sub(visible);
    let log_widget =
        Paragraph::new(all[start..].to_vec()).block(widgets::log_block("Status")).wrap(Wrap { trim: false });
    frame.render_widget(log_widget, chunks[1]);

    let mut lines =
        vec![Line::styled("n: add broker  Enter: start walkthrough  d: delete  Esc: back", theme::hint_style())];
    if !state.status.is_empty() {
        lines.push(Line::styled(state.status.clone(), theme::clock_style()));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[2]);
}

fn draw_new(frame: &mut Frame, area: Rect, state: &PrivacyRemovalState) {
    let mut lines = vec![
        Line::styled("Add Broker", theme::title_style()),
        Line::raw(""),
        field_line("Broker name", state.broker.display(), state.focus == 0),
        field_line("Check URL", state.check_url.display(), state.focus == 1),
        field_line("Opt-out URL", state.optout_url.display(), state.focus == 2),
        field_line("Cost", PRICING_OPTIONS[state.pricing_idx].to_string(), state.focus == 3),
        Line::raw(""),
        Line::styled("Tab: move  Left/Right: change cost  Enter: save  Esc: cancel", theme::hint_style()),
    ];
    if !state.status.is_empty() {
        lines.push(Line::styled(state.status.clone(), theme::clock_style()));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn draw_walkthrough(frame: &mut Frame, area: Rect, state: &PrivacyRemovalState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(9), Constraint::Min(5), Constraint::Length(2)])
        .split(area);

    let broker = state.selected_profile().map(|p| p.broker.as_str()).unwrap_or("");
    let mut header = vec![
        Line::from(vec![Span::styled("Broker: ", theme::title_style()), Span::raw(broker.to_string())]),
        Line::raw(""),
    ];
    let hint = match state.step {
        Step::Intro => {
            header.push(Line::raw("This opens the broker's page in your real browser to check for your info."));
            header.push(Line::raw("This tool never auto-submits anything."));
            header.push(Line::raw("CAPTCHA, identity verification, and document uploads always stay manual."));
            "Enter: open check page  Esc: cancel"
        }
        Step::ConfirmCheck => {
            header.push(Line::raw("Look at the browser. Does it show your info?"));
            "f: found  m: no match  Esc: cancel"
        }
        Step::OptoutIntro => {
            header.push(Line::raw("Next: the opt-out page. Fill ordinary contact fields yourself if prompted."));
            header.push(Line::raw("Never submit through a flow that needs ID upload or attestation"));
            header.push(Line::raw("without personally reviewing it first."));
            "Enter: open opt-out page  Esc: cancel"
        }
        Step::ConfirmOptout => {
            header.push(Line::raw("Finish or pause the broker's opt-out in the browser."));
            "Enter: mark opt-out done  Esc: cancel"
        }
    };
    frame.render_widget(Paragraph::new(header).wrap(Wrap { trim: false }), chunks[0]);

    let visible = chunks[1].height.saturating_sub(2) as usize;
    let all: Vec<Line> = state.log.lines().map(|l| Line::raw(l.clone())).collect();
    let start = all.len().saturating_sub(visible);
    let log_widget =
        Paragraph::new(all[start..].to_vec()).block(widgets::log_block("Log")).wrap(Wrap { trim: false });
    frame.render_widget(log_widget, chunks[1]);

    let mut lines = vec![Line::styled(hint, theme::hint_style())];
    if !state.status.is_empty() {
        lines.push(Line::styled(state.status.clone(), theme::clock_style()));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[2]);
}

fn handle_list_key(state: &mut PrivacyRemovalState, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => Action::Back,
        KeyCode::Up => {
            if !state.profiles.is_empty() {
                state.selected = if state.selected == 0 { state.profiles.len() - 1 } else { state.selected - 1 };
            }
            Action::None
        }
        KeyCode::Down => {
            if !state.profiles.is_empty() {
                state.selected = (state.selected + 1) % state.profiles.len();
            }
            Action::None
        }
        KeyCode::Char('n') => {
            start_new(state);
            Action::None
        }
        KeyCode::Enter => {
            start_walkthrough(state);
            Action::None
        }
        KeyCode::Char('d') => {
            if let Some(profile) = state.selected_profile() {
                let id = profile.id;
                match privacy_removal::delete_profile(state.user_id, id) {
                    Ok(()) => {
                        state.status = "Broker deleted.".to_string();
                        state.refresh();
                    }
                    Err(e) => state.status = format!("Error deleting broker: {e}"),
                }
            }
            Action::None
        }
        _ => Action::None,
    }
}

fn handle_new_key(state: &mut PrivacyRemovalState, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => {
            state.mode = Mode::List;
            state.status.clear();
            Action::None
        }
        KeyCode::Tab | KeyCode::Down => {
            state.focus = (state.focus + 1) % FIELD_COUNT;
            Action::None
        }
        KeyCode::BackTab | KeyCode::Up => {
            state.focus = (state.focus + FIELD_COUNT - 1) % FIELD_COUNT;
            Action::None
        }
        KeyCode::Left | KeyCode::Right if state.focus == 3 => {
            state.pricing_idx = (state.pricing_idx + 1) % PRICING_OPTIONS.len();
            Action::None
        }
        KeyCode::Enter => {
            save_new(state);
            Action::None
        }
        KeyCode::Backspace if state.focus != 3 => {
            active_field(state).backspace();
            Action::None
        }
        KeyCode::Char(c) if state.focus != 3 => {
            active_field(state).push_char(c);
            Action::None
        }
        _ => Action::None,
    }
}

fn active_field(state: &mut PrivacyRemovalState) -> &mut widgets::TextField {
    match state.focus {
        0 => &mut state.broker,
        1 => &mut state.check_url,
        _ => &mut state.optout_url,
    }
}

fn handle_walkthrough_key(state: &mut PrivacyRemovalState, key: KeyEvent) -> Action {
    if key.code == KeyCode::Esc {
        state.mode = Mode::List;
        state.status.clear();
        return Action::None;
    }
    match state.step {
        Step::Intro => {
            if key.code == KeyCode::Enter {
                if let Some(profile) = state.selected_profile() {
                    let url = profile.check_url.clone();
                    let broker = profile.broker.clone();
                    launch_external::open_url(&url);
                    state.log.push(format!("Opened check page for {broker}: {url}"));
                    state.step = Step::ConfirmCheck;
                }
            }
        }
        Step::ConfirmCheck => match key.code {
            KeyCode::Char('f') => {
                if let Some(profile) = state.selected_profile() {
                    let id = profile.id;
                    let broker = profile.broker.clone();
                    let _ = privacy_removal::update_state(state.user_id, id, "found");
                    state.log.push(format!("{broker}: found - your info appears on this broker."));
                    state.refresh();
                    state.step = Step::OptoutIntro;
                }
            }
            KeyCode::Char('m') => {
                if let Some(profile) = state.selected_profile() {
                    let id = profile.id;
                    let broker = profile.broker.clone();
                    let _ = privacy_removal::update_state(state.user_id, id, "no_match");
                    state.log.push(format!("{broker}: no match."));
                    state.refresh();
                    state.mode = Mode::List;
                }
            }
            _ => {}
        },
        Step::OptoutIntro => {
            if key.code == KeyCode::Enter {
                if let Some(profile) = state.selected_profile() {
                    let url = profile.optout_url.clone();
                    let broker = profile.broker.clone();
                    launch_external::open_url(&url);
                    state.log.push(format!("Opened opt-out page for {broker}: {url}"));
                    state.step = Step::ConfirmOptout;
                }
            }
        }
        Step::ConfirmOptout => {
            if key.code == KeyCode::Enter {
                if let Some(profile) = state.selected_profile() {
                    let id = profile.id;
                    let broker = profile.broker.clone();
                    let _ = privacy_removal::update_state(state.user_id, id, "optout_done");
                    state.log.push(format!("{broker}: opt-out done."));
                    state.refresh();
                    state.mode = Mode::List;
                }
            }
        }
    }
    Action::None
}

pub fn handle_key(state: &mut PrivacyRemovalState, key: KeyEvent) -> Action {
    if key.code == KeyCode::Char('q') && key.modifiers.contains(KeyModifiers::CONTROL) {
        return Action::Quit;
    }
    match state.mode {
        Mode::List => handle_list_key(state, key),
        Mode::New => handle_new_key(state, key),
        Mode::Walkthrough => handle_walkthrough_key(state, key),
    }
}
