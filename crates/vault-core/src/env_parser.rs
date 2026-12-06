use std::collections::HashMap;
use vault_common::{SecretString, VaultError, VaultResult};

pub struct EnvParser;

impl EnvParser {
    pub fn parse(content: &str) -> VaultResult<Vec<(String, SecretString)>> {
        let mut results = Vec::new();
        let mut seen_keys = HashMap::new();
        let chars: Vec<char> = content.chars().collect();
        let mut pos = 0;
        let mut line_num = 1;

        while pos < chars.len() {
            while pos < chars.len() && (chars[pos] == ' ' || chars[pos] == '\t') {
                pos += 1;
            }

            if pos >= chars.len() {
                break;
            }

            if chars[pos] == '\n' {
                line_num += 1;
                pos += 1;
                continue;
            }
            if chars[pos] == '\r' {
                pos += 1;
                if pos < chars.len() && chars[pos] == '\n' {
                    pos += 1;
                }
                line_num += 1;
                continue;
            }

            if chars[pos] == '#' {
                while pos < chars.len() && chars[pos] != '\n' && chars[pos] != '\r' {
                    pos += 1;
                }
                continue;
            }

            if pos + 7 <= chars.len() {
                let prefix: String = chars[pos..pos + 7].iter().collect();
                if prefix == "export " {
                    pos += 7;
                    while pos < chars.len() && (chars[pos] == ' ' || chars[pos] == '\t') {
                        pos += 1;
                    }
                }
            }

            let mut key = String::new();
            while pos < chars.len()
                && chars[pos] != '='
                && chars[pos] != ' '
                && chars[pos] != '\t'
                && chars[pos] != '\n'
                && chars[pos] != '\r'
            {
                key.push(chars[pos]);
                pos += 1;
            }

            if key.is_empty() {
                return Err(VaultError::EnvParseError {
                    line: line_num,
                    reason: "Missing environment variable key".into(),
                });
            }

            while pos < chars.len() && (chars[pos] == ' ' || chars[pos] == '\t') {
                pos += 1;
            }

            if pos >= chars.len() || chars[pos] != '=' {
                return Err(VaultError::EnvParseError {
                    line: line_num,
                    reason: format!("Expected '=' after key '{}'", key),
                });
            }
            pos += 1;

            while pos < chars.len() && (chars[pos] == ' ' || chars[pos] == '\t') {
                pos += 1;
            }

            let mut value = String::new();
            if pos < chars.len() {
                match chars[pos] {
                    '\'' => {
                        pos += 1;
                        while pos < chars.len() && chars[pos] != '\'' {
                            if chars[pos] == '\n' {
                                line_num += 1;
                            }
                            value.push(chars[pos]);
                            pos += 1;
                        }
                        if pos >= chars.len() {
                            return Err(VaultError::EnvParseError {
                                line: line_num,
                                reason: "Unclosed single quote".into(),
                            });
                        }
                        pos += 1;
                    }
                    '"' => {
                        pos += 1;
                        while pos < chars.len() && chars[pos] != '"' {
                            if chars[pos] == '\\' && pos + 1 < chars.len() {
                                pos += 1;
                                match chars[pos] {
                                    'n' => value.push('\n'),
                                    'r' => value.push('\r'),
                                    't' => value.push('\t'),
                                    '\\' => value.push('\\'),
                                    '"' => value.push('"'),
                                    other => {
                                        value.push('\\');
                                        value.push(other);
                                    }
                                }
                                pos += 1;
                            } else {
                                if chars[pos] == '\n' {
                                    line_num += 1;
                                }
                                value.push(chars[pos]);
                                pos += 1;
                            }
                        }
                        if pos >= chars.len() {
                            return Err(VaultError::EnvParseError {
                                line: line_num,
                                reason: "Unclosed double quote".into(),
                            });
                        }
                        pos += 1;
                    }
                    _ => {
                        while pos < chars.len() && chars[pos] != '\n' && chars[pos] != '\r' {
                            if chars[pos] == '#' {
                                break;
                            }
                            value.push(chars[pos]);
                            pos += 1;
                        }
                        value = value.trim_end().to_string();
                    }
                }
            }

            while pos < chars.len() && chars[pos] != '\n' && chars[pos] != '\r' {
                pos += 1;
            }

            if seen_keys.contains_key(&key) {
                return Err(VaultError::EnvParseError {
                    line: line_num,
                    reason: format!("Duplicate key '{}'", key),
                });
            }
            seen_keys.insert(key.clone(), line_num);
            results.push((key, SecretString::from(value)));
        }

        Ok(results)
    }

    pub fn serialize(vars: &[(String, SecretString)]) -> String {
        let mut output = String::new();
        for (key, val) in vars {
            let secret = val.expose_secret();
            output.push_str(key);
            output.push('=');
            if secret.contains('\n')
                || secret.contains('"')
                || secret.contains(' ')
                || secret.contains('#')
            {
                output.push('"');
                for c in secret.chars() {
                    match c {
                        '\\' => output.push_str("\\\\"),
                        '"' => output.push_str("\\\""),
                        '\n' => output.push_str("\\n"),
                        '\r' => output.push_str("\\r"),
                        '\t' => output.push_str("\\t"),
                        other => output.push(other),
                    }
                }
                output.push('"');
            } else {
                output.push_str(secret);
            }
            output.push('\n');
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_env_various_formats() {
        let content = r#"
# Comment line
DATABASE_URL=postgresql://user:pass@localhost:5432/db
export JWT_SECRET="super\"secret\nkey"
RAW_TOKEN='no\escape$here'
EMPTY_VAL=
SPACED_KEY = "hello world"
"#;
        let parsed = EnvParser::parse(content).unwrap();
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].0, "DATABASE_URL");
        assert_eq!(
            parsed[0].1.expose_secret(),
            "postgresql://user:pass@localhost:5432/db"
        );
        assert_eq!(parsed[1].0, "JWT_SECRET");
        assert_eq!(parsed[1].1.expose_secret(), "super\"secret\nkey");
        assert_eq!(parsed[2].0, "RAW_TOKEN");
        assert_eq!(parsed[2].1.expose_secret(), "no\\escape$here");
        assert_eq!(parsed[3].0, "EMPTY_VAL");
        assert_eq!(parsed[3].1.expose_secret(), "");
        assert_eq!(parsed[4].0, "SPACED_KEY");
        assert_eq!(parsed[4].1.expose_secret(), "hello world");
    }

    #[test]
    fn test_duplicate_key_error() {
        let content = "FOO=bar\nFOO=baz\n";
        assert!(EnvParser::parse(content).is_err());
    }

    #[test]
    fn test_serialize_and_roundtrip() {
        let original = vec![
            ("DB".to_string(), SecretString::from("postgres://localhost")),
            (
                "SPECIAL".to_string(),
                SecretString::from("line1\nline2\"quoted\""),
            ),
        ];
        let serialized = EnvParser::serialize(&original);
        let parsed = EnvParser::parse(&serialized).unwrap();
        assert_eq!(parsed.len(), original.len());
        assert_eq!(parsed[0].1.expose_secret(), original[0].1.expose_secret());
        assert_eq!(parsed[1].1.expose_secret(), original[1].1.expose_secret());
    }
}
