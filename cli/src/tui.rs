use anyhow::Result;
use crossterm::event::{Event, KeyCode};
use ratatui::{DefaultTerminal, Frame};

pub fn run() -> Result<()> {
    ratatui::run(app)?;

    Ok(())
}

fn app(terminal: &mut DefaultTerminal) -> Result<()> {
    let mut press_count = 0;
    loop {
        terminal.draw(|frame: &mut Frame| render(frame, press_count))?;

        if let Event::Key(key) = crossterm::event::read()?
            && key.is_press()
        {
            if key.code == KeyCode::Char('q') {
                break;
            }

            press_count += 1;
        }
    }

    Ok(())
}

fn render(frame: &mut Frame, press_count: i32) {
    frame.render_widget(format!("hello, {} world!", press_count), frame.area());
}
