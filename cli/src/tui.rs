use anyhow::Result;
use crossterm::event::{Event, KeyCode};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout},
    widgets::{Block, Paragraph},
};
use ratatui_textarea::TextArea;

pub fn run() -> Result<()> {
    ratatui::run(app)?;

    Ok(())
}

fn app(terminal: &mut DefaultTerminal) -> Result<()> {
    let mut textarea = TextArea::default();

    textarea.set_block(Block::bordered());

    loop {
        terminal.draw(|frame: &mut Frame| render(frame, &textarea))?;

        if let Event::Key(key) = crossterm::event::read()?
            && key.is_press()
        {
            if key.code == KeyCode::Char('q') {
                break;
            }

            textarea.input(key);
        }
    }

    Ok(())
}

fn render(frame: &mut Frame, textarea: &TextArea) {
    let [chart_area, input_area] = Layout::default()
        .direction(ratatui::layout::Direction::Vertical)
        .constraints([Constraint::Fill(1), Constraint::Length(5)])
        .areas(frame.area());

    frame.render_widget(
        Paragraph::new("TODO messages list render").block(Block::bordered()),
        chart_area,
    );
    frame.render_widget(textarea, input_area);
}
