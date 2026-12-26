use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Info,
    Warn,
    Error,
}

pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!(
            "{}…",
            text.chars().take(max.saturating_sub(1)).collect::<String>()
        )
    }
}

/// The deleting keys every one-line input shares; false if `key` is not one of them.
pub fn delete_key(buffer: &mut String, key: KeyEvent) -> bool {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Backspace if ctrl || alt => delete_word(buffer),
        // Terminals without the extended keyboard protocol send ctrl+2 as ctrl+space.
        KeyCode::Char('w' | '2' | ' ') if ctrl => delete_word(buffer),
        KeyCode::Char('u') if ctrl => buffer.clear(),
        KeyCode::Backspace => {
            buffer.pop();
        }
        KeyCode::Char('h') if ctrl => {
            buffer.pop();
        }
        _ => return false,
    }
    true
}

fn delete_word(buffer: &mut String) {
    let word_end = buffer.trim_end().len();
    let word_start = buffer[..word_end]
        .char_indices()
        .rfind(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    buffer.truncate(word_start);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_with_an_ellipsis() {
        assert_eq!(clip("short", 10), "short");
        assert_eq!(clip("abcdefghij", 5), "abcd…");
    }

    #[test]
    fn deletes_words_and_characters() {
        let press = |buffer: &mut String, code, modifiers| delete_key(buffer, KeyEvent::new(code, modifiers));
        let mut b = String::from("unpark borrow lööp  ");
        assert!(press(&mut b, KeyCode::Backspace, KeyModifiers::ALT));
        assert_eq!(b, "unpark borrow ");
        press(&mut b, KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(b, "unpark ");
        press(&mut b, KeyCode::Backspace, KeyModifiers::NONE);
        press(&mut b, KeyCode::Char('2'), KeyModifiers::CONTROL);
        assert_eq!(b, "");
        assert!(!press(&mut b, KeyCode::Char('w'), KeyModifiers::NONE));
    }
}
