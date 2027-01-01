use futures_util::StreamExt;
use std::sync::Arc;

use anyhow::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEvent};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout},
    style::{Color, Stylize},
    text::Line,
    widgets::{Block, Paragraph, Wrap},
};
use ratatui_textarea::TextArea;
use tokio::{sync::mpsc::UnboundedSender, task::JoinHandle};
use yunxiu_core::{
    llm::{ChatEvent, LlmClient, Message, Role},
    session::Session,
};

pub enum AppEvent {
    Chat(ChatEvent),
    Done,
    Err(String),
}

struct App {
    session: Session,
    active_spawn: Option<JoinHandle<()>>,
    llm_client: Arc<LlmClient>,
    stream: bool,
    textarea: TextArea<'static>,
    stream_content: String,
    stream_reasoning: String,
}

impl App {
    pub fn new(llm_client: LlmClient, stream: bool) -> Self {
        let mut app = Self {
            active_spawn: None,
            session: Session::new(),
            llm_client: Arc::new(llm_client),
            stream,
            textarea: TextArea::default(),
            stream_content: String::new(),
            stream_reasoning: String::new(),
        };

        let message = Message {
            role: Role::System,
            content: "你是 yunxiu".to_string(),
            reasoning: None,
        };

        app.session.add_message(message);

        app
    }
}

pub async fn run(llm_client: LlmClient, stream: bool) -> Result<()> {
    let mut app = App::new(llm_client, stream);

    app.textarea.set_block(Block::bordered());
    app.textarea
        .set_wrap_mode(ratatui_textarea::WrapMode::WordOrGlyph);

    let mut terminal = ratatui::init();

    let result = tui_loop(&mut app, &mut terminal).await;

    ratatui::restore();

    result
}

async fn tui_loop(app: &mut App, terminal: &mut DefaultTerminal) -> Result<()> {
    let mut events = EventStream::new();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AppEvent>();

    loop {
        terminal.draw(|frame: &mut Frame| render(frame, app))?;

        tokio::select! {
            Some(event) = rx.recv() => {
                app_event(app, event);
            }
             Some(event) = events.next() => {
                 if let Event::Key(key) = event? {
                     let action = key_event(app, key, tx.clone());

                     match action {
                         LoopAction::Break => {
                             break;
                         }
                         LoopAction::Continue => { }
                     }
                 }
             }

        };
    }

    Ok(())
}

enum LoopAction {
    Break,
    Continue,
}

fn key_event(app: &mut App, key: KeyEvent, tx: UnboundedSender<AppEvent>) -> LoopAction {
    if key.is_press() {
        if app.active_spawn.is_none() && key.code == KeyCode::Enter {
            let stream = app.stream;
            let arc_llm_client = Arc::clone(&app.llm_client);

            app.session.add_message(Message {
                role: Role::User,
                content: app.textarea.lines().join(""),
                reasoning: None,
            });

            app.textarea.clear();
            let messages = app.session.messages().to_vec();

            app.active_spawn = Some(tokio::spawn(do_chat(arc_llm_client, tx, messages, stream)));

            return LoopAction::Continue;
        }

        if key.code == KeyCode::Esc {
            return LoopAction::Break;
        }

        app.textarea.input(key);
    }

    LoopAction::Continue
}

fn app_event(app: &mut App, event: AppEvent) {
    match event {
        AppEvent::Chat(chat_event) => {
            match chat_event {
                ChatEvent::Content(content) => app.stream_content.push_str(&content),
                ChatEvent::Reasoning(reasoning) => app.stream_reasoning.push_str(&reasoning),
            };
        }
        AppEvent::Err(err) => {
            println!("{err}")
        }
        AppEvent::Done => {
            let message = Message {
                role: Role::Assistant,
                content: app.stream_content.clone(),
                reasoning: Some(app.stream_reasoning.clone()),
            };

            app.session.add_message(message);

            app.stream_reasoning.clear();
            app.stream_content.clear();
            app.active_spawn = None;
        }
    };
}

fn render(frame: &mut Frame, app: &mut App) {
    let textarea = &app.textarea;
    let [chart_area, input_area] = Layout::default()
        .direction(ratatui::layout::Direction::Vertical)
        .constraints([Constraint::Fill(1), Constraint::Length(5)])
        .areas(frame.area());

    let mut lines: Vec<Line<'_>> = Vec::new();
    for message in app.session.messages() {
        if message.role == Role::System {
            continue;
        }

        if let Some(reasoning) = &message.reasoning {
            let line = Line::raw(reasoning);

            lines.push(line);
        }

        let mut line = Line::raw(&message.content).fg(Color::Gray);
        if message.role == Role::User {
            line = line.bg(Color::Cyan);
        }

        lines.push(line);
    }

    if !app.stream_reasoning.is_empty() {
        lines.push(Line::raw(&app.stream_reasoning));
    }

    if !app.stream_content.is_empty() {
        lines.push(Line::raw(&app.stream_content).fg(Color::Gray));
    }

    let mut para = Paragraph::new(lines)
        .block(Block::bordered())
        .wrap(Wrap { trim: false });

    let max_scroll = para
        .line_count(chart_area.width)
        .saturating_sub(chart_area.height as usize) as u16;

    para = para.scroll((max_scroll, 0));

    frame.render_widget(para, chart_area);
    frame.render_widget(textarea, input_area);
}

async fn do_chat(
    llm_client: Arc<LlmClient>,
    tx: UnboundedSender<AppEvent>,
    messages: Vec<Message>,
    stream: bool,
) {
    let result = if stream {
        chat_stream(&llm_client, &tx, &messages).await
    } else {
        chat(&llm_client, &tx, &messages).await
    };

    let _ = match result {
        Ok(_) => tx.send(AppEvent::Done),
        Err(err) => tx.send(AppEvent::Err(format!("{err:#}"))),
    };
}

//  发送单次流式对话并通过 tx 发送结果
async fn chat_stream(
    llm_client: &LlmClient,
    tx: &UnboundedSender<AppEvent>,
    messages: &[Message],
) -> Result<()> {
    let mut stream = llm_client.chat_stream(messages).await?;

    while let Some(event) = stream.next().await {
        let event = event?;
        if tx.send(AppEvent::Chat(event)).is_err() {
            break;
        }
    }

    Ok(())
}

// 发送单次非流式对话并通过 tx 发送结果
async fn chat(
    llm_client: &LlmClient,
    tx: &UnboundedSender<AppEvent>,
    message: &[Message],
) -> Result<()> {
    let reply = llm_client.chat(message).await?;

    if let Some(reasoning) = reply.reasoning {
        let _ = tx.send(AppEvent::Chat(ChatEvent::Reasoning(reasoning)));
    }

    let _ = tx.send(AppEvent::Chat(ChatEvent::Content(reply.content)));

    Ok(())
}
