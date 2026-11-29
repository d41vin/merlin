//! Versioned, DPAPI-wrapped AES-256-GCM envelope for private attachments.
//!
//! Format v1 (all integers big-endian):
//!   magic `MLATTCH1` (8) | version u16 | context length u16 | wrapped-key length u32 |
//!   nonce (12) | context bytes | DPAPI-wrapped AES key | ciphertext + GCM tag
//!
//! The magic, version, context length, and context bytes are authenticated as AES-GCM AAD. The
//! context binds the envelope to an attachment/derivative identity. There is no plaintext
//! fallback. DPAPI recovery remains tied to the current Windows user's profile and master keys.

use zeroize::Zeroizing;

use crate::error::{AppError, AppErrorCode};
use crate::security::dpapi_aes_gcm::{
    decrypt_sensitive_bytes_with_aad, encrypt_sensitive_bytes_with_aad, DpapiAesGcmEnvelope,
};

const MAGIC: &[u8; 8] = b"MLATTCH1";
const VERSION: u16 = 1;
const HEADER_LENGTH: usize = 28;
const NONCE_LENGTH: usize = 12;
const MAX_CONTEXT_LENGTH: usize = 512;
const MAX_WRAPPED_KEY_LENGTH: usize = 16 * 1024;
const GCM_TAG_LENGTH: usize = 16;

pub fn encrypt_attachment_bytes(plaintext: &[u8], context: &str) -> Result<Vec<u8>, AppError> {
    let context_bytes = validate_context(context)?;
    let context_length = u16::try_from(context_bytes.len())
        .map_err(|_| envelope_error("attachment context is too long"))?;
    let aad = build_aad(context_length, context_bytes);
    let envelope = encrypt_sensitive_bytes_with_aad(plaintext, &aad)?;
    let wrapped_length = u32::try_from(envelope.wrapped_key.len())
        .map_err(|_| envelope_error("wrapped attachment key is too long"))?;

    let mut output = Vec::with_capacity(
        HEADER_LENGTH
            + context_bytes.len()
            + envelope.wrapped_key.len()
            + envelope.ciphertext.len(),
    );
    output.extend_from_slice(MAGIC);
    output.extend_from_slice(&VERSION.to_be_bytes());
    output.extend_from_slice(&context_length.to_be_bytes());
    output.extend_from_slice(&wrapped_length.to_be_bytes());
    output.extend_from_slice(&envelope.nonce);
    output.extend_from_slice(context_bytes);
    output.extend_from_slice(&envelope.wrapped_key);
    output.extend_from_slice(&envelope.ciphertext);
    Ok(output)
}

pub fn decrypt_attachment_bytes(
    envelope: &[u8],
    expected_context: &str,
) -> Result<Zeroizing<Vec<u8>>, AppError> {
    let expected = validate_context(expected_context)?;
    let parsed = parse_envelope(envelope)?;
    if parsed.context != expected {
        return Err(envelope_error(
            "attachment envelope context does not match the requested attachment",
        ));
    }
    let aad = build_aad(parsed.context_length, parsed.context);
    let crypto_envelope = DpapiAesGcmEnvelope {
        wrapped_key: parsed.wrapped_key.to_vec(),
        nonce: parsed.nonce,
        ciphertext: parsed.ciphertext.to_vec(),
    };
    decrypt_sensitive_bytes_with_aad(&crypto_envelope, &aad)
}

struct ParsedEnvelope<'a> {
    context_length: u16,
    context: &'a [u8],
    nonce: [u8; NONCE_LENGTH],
    wrapped_key: &'a [u8],
    ciphertext: &'a [u8],
}

fn parse_envelope(input: &[u8]) -> Result<ParsedEnvelope<'_>, AppError> {
    if input.len() < HEADER_LENGTH {
        return Err(envelope_error("attachment envelope is truncated"));
    }
    if &input[..8] != MAGIC {
        return Err(envelope_error("attachment envelope magic is invalid"));
    }
    let version = u16::from_be_bytes([input[8], input[9]]);
    if version != VERSION {
        return Err(envelope_error(
            "attachment envelope version is not supported",
        ));
    }
    let context_length = u16::from_be_bytes([input[10], input[11]]);
    let wrapped_length = u32::from_be_bytes([input[12], input[13], input[14], input[15]]);
    let context_length = usize::from(context_length);
    let wrapped_length = usize::try_from(wrapped_length)
        .map_err(|_| envelope_error("wrapped attachment key length is invalid"))?;
    if context_length == 0 || context_length > MAX_CONTEXT_LENGTH {
        return Err(envelope_error(
            "attachment envelope context length is invalid",
        ));
    }
    if wrapped_length == 0 || wrapped_length > MAX_WRAPPED_KEY_LENGTH {
        return Err(envelope_error(
            "attachment envelope wrapped-key length is invalid",
        ));
    }
    let context_end = HEADER_LENGTH
        .checked_add(context_length)
        .ok_or_else(|| envelope_error("attachment envelope length overflow"))?;
    let wrapped_end = context_end
        .checked_add(wrapped_length)
        .ok_or_else(|| envelope_error("attachment envelope length overflow"))?;
    if wrapped_end + GCM_TAG_LENGTH > input.len() {
        return Err(envelope_error("attachment envelope is truncated"));
    }
    let context = &input[HEADER_LENGTH..context_end];
    std::str::from_utf8(context)
        .map_err(|_| envelope_error("attachment envelope context is not valid UTF-8"))?;
    let mut nonce = [0_u8; NONCE_LENGTH];
    nonce.copy_from_slice(&input[16..28]);
    Ok(ParsedEnvelope {
        context_length: u16::try_from(context_length)
            .map_err(|_| envelope_error("attachment context is too long"))?,
        context,
        nonce,
        wrapped_key: &input[context_end..wrapped_end],
        ciphertext: &input[wrapped_end..],
    })
}

fn validate_context(context: &str) -> Result<&[u8], AppError> {
    if context.is_empty()
        || context.len() > MAX_CONTEXT_LENGTH
        || context.chars().any(char::is_control)
    {
        return Err(envelope_error("attachment context is invalid"));
    }
    Ok(context.as_bytes())
}

fn build_aad(context_length: u16, context: &[u8]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(12 + context.len());
    aad.extend_from_slice(MAGIC);
    aad.extend_from_slice(&VERSION.to_be_bytes());
    aad.extend_from_slice(&context_length.to_be_bytes());
    aad.extend_from_slice(context);
    aad
}

fn envelope_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::Crypto, message)
}
