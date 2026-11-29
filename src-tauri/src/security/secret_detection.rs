//! Bounded, local, content-free secret detection for attachment imports.
//!
//! Detection is deliberately conservative and explainable. It never returns or logs a matched
//! value, and a clean result is not a guarantee that a file contains no secret. Screenshots can
//! contain rendered text that is not observable without OCR, which Merlin does not perform.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretCategory {
    ApiKey,
    PrivateKey,
    Password,
    RecoveryCode,
}

impl SecretCategory {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ApiKey => "api_key",
            Self::PrivateKey => "private_key",
            Self::Password => "password",
            Self::RecoveryCode => "recovery_code",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretFinding {
    pub category: SecretCategory,
    pub count: usize,
}

const API_KEY_PREFIXES: [(&[u8], usize); 12] = [
    (b"sk-", 20),
    (b"sk_live_", 16),
    (b"rk_live_", 16),
    (b"ghp_", 20),
    (b"gho_", 20),
    (b"ghu_", 20),
    (b"ghs_", 20),
    (b"ghr_", 20),
    (b"AIza", 35),
    (b"xoxb-", 10),
    (b"xoxp-", 10),
    (b"glpat-", 20),
];

const PASSWORD_LABELS: [&[u8]; 5] = [
    b"password",
    b"passwd",
    b"pwd",
    b"api_secret",
    b"client_secret",
];
const RECOVERY_LABELS: [&[u8]; 4] = [
    b"recovery code",
    b"recovery codes",
    b"backup code",
    b"backup codes",
];

pub fn detect_secrets(bytes: &[u8]) -> Vec<SecretFinding> {
    let api_key = count_api_keys(bytes);
    let private_key = count_private_keys(bytes);
    let password = count_password_assignments(bytes);
    let recovery_code = count_recovery_codes(bytes);
    let mut findings = Vec::new();
    for (category, count) in [
        (SecretCategory::ApiKey, api_key),
        (SecretCategory::PrivateKey, private_key),
        (SecretCategory::Password, password),
        (SecretCategory::RecoveryCode, recovery_code),
    ] {
        if count > 0 {
            findings.push(SecretFinding { category, count });
        }
    }
    findings
}

pub fn describe_findings(findings: &[SecretFinding]) -> Vec<String> {
    findings
        .iter()
        .map(|finding| match finding.category {
            SecretCategory::ApiKey => "a possible API key".to_owned(),
            SecretCategory::PrivateKey => "a possible private key".to_owned(),
            SecretCategory::Password => "a possible password assignment".to_owned(),
            SecretCategory::RecoveryCode => "a possible recovery code".to_owned(),
        })
        .collect()
}

fn count_api_keys(bytes: &[u8]) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index < bytes.len() {
        let mut matched = false;
        for (prefix, minimum_after) in API_KEY_PREFIXES {
            if starts_with_at(bytes, index, prefix) {
                let start = index + prefix.len();
                let length = token_length(&bytes[start..], is_api_key_byte);
                if length >= minimum_after {
                    count += 1;
                    index = start + length;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            index += 1;
        }
    }
    count
}

fn count_private_keys(bytes: &[u8]) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index < bytes.len() {
        if starts_with_at(bytes, index, b"PRIVATE KEY-----") {
            let begin = index.saturating_sub(48);
            if contains_between(&bytes[begin..index], b"-----BEGIN ") {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_password_assignments(bytes: &[u8]) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index < bytes.len() {
        let mut label_length = 0;
        for label in PASSWORD_LABELS {
            if starts_with_ignore_ascii_case(bytes, index, label) {
                label_length = label.len();
                break;
            }
        }
        if label_length == 0 {
            index += 1;
            continue;
        }
        let mut cursor = index + label_length;
        while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t' | b'"' | b'\'') {
            cursor += 1;
        }
        if cursor < bytes.len() && matches!(bytes[cursor], b':' | b'=') {
            cursor += 1;
            while cursor < bytes.len()
                && matches!(bytes[cursor], b' ' | b'\t' | b'"' | b'\'' | b'`')
            {
                cursor += 1;
            }
            let value_start = cursor;
            while cursor < bytes.len() && is_password_value_byte(bytes[cursor]) {
                cursor += 1;
            }
            if cursor - value_start >= 8 {
                let value = &bytes[value_start..cursor];
                if !is_placeholder_value(value) {
                    count += 1;
                }
            }
            index = cursor.max(index + 1);
        } else {
            index += label_length;
        }
    }
    count
}

fn count_recovery_codes(bytes: &[u8]) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index < bytes.len() {
        let mut label_length = 0;
        for label in RECOVERY_LABELS {
            if starts_with_ignore_ascii_case(bytes, index, label) {
                label_length = label.len();
                break;
            }
        }
        if label_length == 0 {
            index += 1;
            continue;
        }
        let window_end = (index + label_length + 120).min(bytes.len());
        let mut cursor = index + label_length;
        let mut found = false;
        while cursor < window_end {
            if is_recovery_code_byte(bytes[cursor]) {
                let start = cursor;
                while cursor < window_end && is_recovery_code_byte(bytes[cursor]) {
                    cursor += 1;
                }
                let token = &bytes[start..cursor];
                if looks_like_recovery_code(token) {
                    found = true;
                    break;
                }
            } else {
                cursor += 1;
            }
        }
        if found {
            count += 1;
        }
        index += label_length;
    }
    count
}

fn looks_like_recovery_code(token: &[u8]) -> bool {
    if token.len() < 8 || token.len() > 20 {
        return false;
    }
    let mut digits = 0;
    let mut letters = 0;
    for byte in token {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte.is_ascii_alphabetic() {
            letters += 1;
        } else if *byte != b'-' {
            return false;
        }
    }
    digits > 0 && letters > 0
}

fn is_placeholder_value(value: &[u8]) -> bool {
    const PLACEHOLDERS: [&[u8]; 10] = [
        b"redacted",
        b"password",
        b"passwd",
        b"example",
        b"changeme",
        b"placeholder",
        b"null",
        b"none",
        b"undefined",
        b"your-password",
    ];
    if value.is_empty() {
        return true;
    }
    if matches!(value[0], b'<' | b'$' | b'{' | b'[' | b'*') {
        return true;
    }
    let lower = ascii_lowercase(value);
    PLACEHOLDERS.contains(&lower.as_slice())
}

fn ascii_lowercase(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(u8::to_ascii_lowercase).collect()
}

fn is_api_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

fn is_password_value_byte(byte: u8) -> bool {
    !matches!(
        byte,
        b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b'`' | b',' | b';' | b'<' | b'>' | b'|'
    )
}

fn is_recovery_code_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

fn token_length(bytes: &[u8], predicate: fn(u8) -> bool) -> usize {
    bytes.iter().take_while(|byte| predicate(**byte)).count()
}

fn starts_with_at(bytes: &[u8], index: usize, needle: &[u8]) -> bool {
    bytes
        .get(index..index + needle.len())
        .is_some_and(|candidate| candidate == needle)
}

fn starts_with_ignore_ascii_case(bytes: &[u8], index: usize, needle: &[u8]) -> bool {
    bytes
        .get(index..index + needle.len())
        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(needle))
}

fn contains_between(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::{detect_secrets, SecretCategory};

    #[test]
    fn placeholder_and_benign_text_is_not_flagged() {
        assert!(detect_secrets(b"# Notes\n\nPassword: <redacted>\n").is_empty());
        assert!(detect_secrets(b"Password: example\n").is_empty());
        assert!(detect_secrets(b"The password policy requires 12 characters.\n").is_empty());
        assert!(detect_secrets(b"sk- is a prefix, not a key.\n").is_empty());
    }

    #[test]
    fn full_secret_fixtures_are_categorised() {
        let findings = detect_secrets(
            b"key sk-proj-abcdefghijklmnopqrstuvwxyz012345\npassword: hunter2hunter2\n",
        );
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].category, SecretCategory::ApiKey);
        assert_eq!(findings[1].category, SecretCategory::Password);
        let recovery = detect_secrets(b"Recovery code: ABCD-1234-EFGH\n");
        assert_eq!(recovery[0].category, SecretCategory::RecoveryCode);
        let private = detect_secrets(b"-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n");
        assert_eq!(private[0].category, SecretCategory::PrivateKey);
    }
}
