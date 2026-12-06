use std::fmt;
use std::time::Instant;
use vault_common::SecretString;
use zeroize::Zeroize;
use zeroize::Zeroizing;

/// Fixed-length mask rendered for secret values so secret lengths are never inferred.
pub const FIXED_MASK_UNICODE: &str = "••••••••••••";
pub const FIXED_MASK_ASCII: &str = "************";

/// Strips ANSI CSI/OSC escape sequences and C0/C1 control characters from untrusted text.
pub fn sanitize_terminal_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
            continue;
        }

        if ch == '\n' || ch == '\r' || ch == '\t' {
            out.push(' ');
            continue;
        }

        let code = ch as u32;
        if code < 0x20 || (0x7f..=0x9f).contains(&code) {
            continue;
        }

        out.push(ch);
    }

    out
}

/// Sensitive input buffer backed by `Zeroizing<String>`.
///
/// Does not expose plaintext in `Debug` or `Display` and zeroes buffers before release.
pub struct SecureTextBuffer {
    buf: Zeroizing<String>,
    cursor: usize,
}

impl Default for SecureTextBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for SecureTextBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecureTextBuffer")
            .field("len", &self.len_chars())
            .finish()
    }
}

impl SecureTextBuffer {
    pub fn new() -> Self {
        Self {
            buf: Zeroizing::new(String::new()),
            cursor: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn len_chars(&self) -> usize {
        self.buf.chars().count()
    }

    pub fn cursor_chars(&self) -> usize {
        self.cursor
    }

    pub fn as_str(&self) -> &str {
        self.buf.as_str()
    }

    pub fn to_secret_string(&self) -> SecretString {
        SecretString::from(self.buf.as_str())
    }

    pub fn set_from_secret(&mut self, secret: &SecretString) {
        self.clear();
        self.buf.push_str(secret.expose_secret());
        self.cursor = self.len_chars();
    }

    pub fn clear(&mut self) {
        self.buf.zeroize();
        self.cursor = 0;
    }

    pub fn insert_char(&mut self, ch: char) {
        if ch.is_control() {
            return;
        }
        let byte_idx = self.char_to_byte_idx(self.cursor);
        self.buf.insert(byte_idx, ch);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, text: &str) {
        for ch in text.chars() {
            if !ch.is_control() {
                self.insert_char(ch);
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = self.cursor - 1;
        let start = self.char_to_byte_idx(prev);
        let end = self.char_to_byte_idx(self.cursor);
        self.buf.replace_range(start..end, "");
        self.cursor = prev;
    }

    pub fn delete(&mut self) {
        let len = self.len_chars();
        if self.cursor >= len {
            return;
        }
        let start = self.char_to_byte_idx(self.cursor);
        let end = self.char_to_byte_idx(self.cursor + 1);
        self.buf.replace_range(start..end, "");
    }

    pub fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    pub fn move_right(&mut self) {
        if self.cursor < self.len_chars() {
            self.cursor += 1;
        }
    }

    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.len_chars();
    }

    fn char_to_byte_idx(&self, char_idx: usize) -> usize {
        self.buf
            .char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or_else(|| self.buf.len())
    }
}

impl Drop for SecureTextBuffer {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Temporarily revealed secret value held only for a bounded interval.
pub struct RevealedSecret {
    pub project: String,
    pub env: String,
    pub key: String,
    pub value: SecretString,
    pub expires_at: Instant,
}

impl Drop for RevealedSecret {
    fn drop(&mut self) {
        self.value.zeroize();
    }
}

/// Parses a command line into argv tokens without invoking a shell interpreter.
pub fn parse_command_line(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;

    for ch in input.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    in_token = true;
                } else if ch.is_whitespace() {
                    if in_token {
                        args.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else {
                    current.push(ch);
                    in_token = true;
                }
            }
        }
    }

    if quote.is_some() {
        return Err("Unclosed quote in command arguments".to_string());
    }
    if in_token {
        args.push(current);
    }
    if args.is_empty() {
        return Err("Command cannot be empty".to_string());
    }
    Ok(args)
}
