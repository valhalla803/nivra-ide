use crate::text_input::TextInput;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(super) enum TextInputAction {
    Ignored,
    Moved,
    Changed,
    RequestCopy(String),
    RequestCut(String),
    RequestPaste,
}

pub(super) fn apply_text_input_key(input: &mut TextInput, key: KeyEvent) -> TextInputAction {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    match key.code {
        KeyCode::Char('c') | KeyCode::Char('C') if ctrl => {
            TextInputAction::RequestCopy(input.text.clone())
        }
        KeyCode::Char('x') | KeyCode::Char('X') if ctrl => {
            let text = input.text.clone();
            input.clear();
            TextInputAction::RequestCut(text)
        }
        KeyCode::Char('v') | KeyCode::Char('V') if ctrl => TextInputAction::RequestPaste,
        KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
            if !input.is_empty() {
                input.clear();
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Char('w') | KeyCode::Char('W') if ctrl => {
            if input.delete_word_backward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Char('a') | KeyCode::Char('A') if ctrl => {
            input.move_home();
            TextInputAction::Moved
        }
        KeyCode::Char('e') | KeyCode::Char('E') if ctrl => {
            input.move_end();
            TextInputAction::Moved
        }
        KeyCode::Backspace if ctrl || alt => {
            if input.delete_word_backward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Delete if ctrl || alt => {
            if input.delete_word_forward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Backspace => {
            if input.backspace() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Delete => {
            if input.delete_forward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Left if ctrl || alt => {
            input.move_word_left();
            TextInputAction::Moved
        }
        KeyCode::Right if ctrl || alt => {
            input.move_word_right();
            TextInputAction::Moved
        }
        KeyCode::Left => {
            input.move_left();
            TextInputAction::Moved
        }
        KeyCode::Right => {
            input.move_right();
            TextInputAction::Moved
        }
        KeyCode::Home => {
            input.move_home();
            TextInputAction::Moved
        }
        KeyCode::End => {
            input.move_end();
            TextInputAction::Moved
        }
        KeyCode::Char(c) if !ctrl && !alt => {
            input.insert_char(c);
            TextInputAction::Changed
        }
        _ => TextInputAction::Ignored,
    }
}
