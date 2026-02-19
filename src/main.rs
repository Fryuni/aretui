mod app;
mod diff;
mod gh;
mod ui;

use std::sync::Arc;
use std::time::Duration;

use app::{Action, App, Effect, Msg, Screen};
use clap::Parser;
use color_eyre::eyre::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use futures_util::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::sync::{mpsc, Semaphore};

#[derive(Parser, Debug)]
#[command(name = "aretui", about = "Terminal-native GitHub PR review")]
struct Args {
    #[arg(long, value_name = "owner/repo")]
    repo: Option<String>,
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = std::io::stdout();
        let _ = stdout.execute(LeaveAlternateScreen);
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let mut stdout = std::io::stdout();
        let _ = stdout.execute(LeaveAlternateScreen);
        previous_hook(panic_info);
    }));

    let args = Args::parse();

    gh::check_gh_available()?;

    enable_raw_mode()?;
    std::io::stdout().execute(EnterAlternateScreen)?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(std::io::stdout());
    let mut terminal = Terminal::new(backend)?;

    let repo = args.repo.unwrap_or_default();
    let mut app = App::new(repo);
    let semaphore = Arc::new(Semaphore::new(4));
    let (msg_tx, mut msg_rx) = mpsc::channel::<Msg>(128);

    dispatch_effects(
        vec![Effect::FetchPrList {
            generation: app.generation,
            repo: app.repo.clone(),
        }],
        &msg_tx,
        semaphore.clone(),
    );

    let mut event_stream = EventStream::new();
    let mut ticker = tokio::time::interval(Duration::from_millis(33));
    let mut should_quit = false;

    while !should_quit {
        terminal.draw(|f| ui::render(f, &app))?;

        tokio::select! {
            _ = ticker.tick() => {
                app.tick_status();
            }
            maybe_event = event_stream.next() => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    if key.kind == KeyEventKind::Press {
                        let action = map_key_to_action(&app, key.code, key.modifiers);
                        let (effects, quit) = app.apply_action(action);
                        if quit {
                            should_quit = true;
                        }
                        dispatch_effects(effects, &msg_tx, semaphore.clone());
                    }
                }
            }
            maybe_msg = msg_rx.recv() => {
                if let Some(msg) = maybe_msg {
                    let effects = app.apply_msg(msg);
                    dispatch_effects(effects, &msg_tx, semaphore.clone());
                }
            }
        }
    }

    Ok(())
}

fn map_key_to_action(app: &App, code: KeyCode, modifiers: KeyModifiers) -> Action {
    if app.overlay.is_some() {
        return Action::OverlayKey { code, modifiers };
    }

    if let Screen::Review(review) = &app.screen {
        if code == KeyCode::Esc && review.visual.anchor.is_some() {
            return Action::ClearVisual;
        }
        if code == KeyCode::Esc || (code == KeyCode::Char('q') && modifiers == KeyModifiers::NONE) {
            return Action::Back;
        }
    }

    match (&app.screen, code, modifiers) {
        (Screen::PrList(_), KeyCode::Char('q'), KeyModifiers::NONE) => Action::Quit,
        (Screen::PrList(_), KeyCode::Char('j'), KeyModifiers::NONE) => Action::MoveDown,
        (Screen::PrList(_), KeyCode::Char('k'), KeyModifiers::NONE) => Action::MoveUp,
        (Screen::PrList(_), KeyCode::Char('d'), KeyModifiers::CONTROL) => Action::PageDown,
        (Screen::PrList(_), KeyCode::Char('u'), KeyModifiers::CONTROL) => Action::PageUp,
        (Screen::PrList(_), KeyCode::Enter, _) => Action::SelectPr,

        (Screen::Review(_), KeyCode::Char('j'), KeyModifiers::NONE) => Action::MoveDown,
        (Screen::Review(_), KeyCode::Char('k'), KeyModifiers::NONE) => Action::MoveUp,
        (Screen::Review(_), KeyCode::Char('d'), KeyModifiers::CONTROL) => Action::PageDown,
        (Screen::Review(_), KeyCode::Char('u'), KeyModifiers::CONTROL) => Action::PageUp,
        (Screen::Review(_), KeyCode::Char('{'), KeyModifiers::NONE) => Action::PrevFile,
        (Screen::Review(_), KeyCode::Char('}'), KeyModifiers::NONE) => Action::NextFile,
        (Screen::Review(_), KeyCode::Char('V'), KeyModifiers::SHIFT) => Action::ToggleVisualMode,
        (Screen::Review(_), KeyCode::Char('c'), KeyModifiers::NONE) => Action::OpenCommentInput,
        (Screen::Review(_), KeyCode::Char('a'), KeyModifiers::NONE) => Action::OpenReviewSubmit(gh::ReviewEvent::Approve),
        (Screen::Review(_), KeyCode::Char('r'), KeyModifiers::NONE) => {
            Action::OpenReviewSubmit(gh::ReviewEvent::RequestChanges)
        }
        (Screen::Review(_), KeyCode::Char('C'), KeyModifiers::SHIFT) => Action::OpenReviewSubmit(gh::ReviewEvent::Comment),
        (Screen::Review(_), KeyCode::Char('p'), KeyModifiers::NONE) => Action::OpenExistingComments,
        _ => Action::Noop,
    }
}

fn dispatch_effects(effects: Vec<Effect>, msg_tx: &mpsc::Sender<Msg>, semaphore: Arc<Semaphore>) {
    for effect in effects {
        let tx = msg_tx.clone();
        let sem = semaphore.clone();
        tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                let _ = tx
                    .send(Msg::Error {
                        generation: 0,
                        message: "Failed to acquire semaphore permit".to_string(),
                    })
                    .await;
                return;
            };
            match effect {
                Effect::FetchPrList { generation, repo } => {
                    let result = tokio::task::spawn_blocking(move || gh::list_prs(&repo)).await;
                    let msg = match result {
                        Ok(Ok(prs)) => Msg::PrListLoaded { generation, prs },
                        Ok(Err(err)) => Msg::Error {
                            generation,
                            message: format!("{err}"),
                        },
                        Err(err) => Msg::Error {
                            generation,
                            message: format!("task join error: {err}"),
                        },
                    };
                    let _ = tx.send(msg).await;
                }
                Effect::FetchDiff {
                    generation,
                    repo,
                    number,
                } => {
                    let result = tokio::task::spawn_blocking(move || gh::get_diff(&repo, number)).await;
                    let msg = match result {
                        Ok(Ok(diff)) => Msg::DiffLoaded { generation, diff },
                        Ok(Err(err)) => Msg::Error {
                            generation,
                            message: format!("{err}"),
                        },
                        Err(err) => Msg::Error {
                            generation,
                            message: format!("task join error: {err}"),
                        },
                    };
                    let _ = tx.send(msg).await;
                }
                Effect::FetchComments {
                    generation,
                    repo,
                    number,
                } => {
                    let result = tokio::task::spawn_blocking(move || gh::list_comments(&repo, number)).await;
                    let msg = match result {
                        Ok(Ok(comments)) => Msg::CommentsLoaded {
                            generation,
                            comments,
                        },
                        Ok(Err(err)) => Msg::Error {
                            generation,
                            message: format!("{err}"),
                        },
                        Err(err) => Msg::Error {
                            generation,
                            message: format!("task join error: {err}"),
                        },
                    };
                    let _ = tx.send(msg).await;
                }
                Effect::FetchPrMeta {
                    generation,
                    repo,
                    number,
                } => {
                    let result = tokio::task::spawn_blocking(move || gh::get_pr_meta(&repo, number)).await;
                    let msg = match result {
                        Ok(Ok(meta)) => Msg::PrMetaLoaded { generation, meta },
                        Ok(Err(err)) => Msg::Error {
                            generation,
                            message: format!("{err}"),
                        },
                        Err(err) => Msg::Error {
                            generation,
                            message: format!("task join error: {err}"),
                        },
                    };
                    let _ = tx.send(msg).await;
                }
                Effect::SubmitReview {
                    generation,
                    repo,
                    number,
                    payload,
                } => {
                    let result = tokio::task::spawn_blocking(move || gh::submit_review(&repo, number, payload)).await;
                    let msg = match result {
                        Ok(Ok(())) => Msg::ReviewSubmitted { generation },
                        Ok(Err(err)) => Msg::Error {
                            generation,
                            message: format!("{err}"),
                        },
                        Err(err) => Msg::Error {
                            generation,
                            message: format!("task join error: {err}"),
                        },
                    };
                    let _ = tx.send(msg).await;
                }
            }
        });
    }
}
