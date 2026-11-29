use merlin::error::AppErrorCode;
use merlin::security::attachment_envelope::{decrypt_attachment_bytes, encrypt_attachment_bytes};

const CONTEXT: &str = "attachment/11111111-1111-4111-8111-111111111111/payload/v1";

#[cfg(windows)]
#[test]
fn versioned_envelope_round_trips_and_binds_context() {
    let plaintext = b"private attachment bytes\n\x00\x01\x02";
    let envelope = encrypt_attachment_bytes(plaintext, CONTEXT).expect("encrypt");
    assert_eq!(&envelope[..8], b"MLATTCH1");
    assert!(!envelope
        .windows(plaintext.len())
        .any(|window| window == plaintext));
    let decrypted = decrypt_attachment_bytes(&envelope, CONTEXT).expect("decrypt");
    assert_eq!(decrypted.as_slice(), plaintext);

    let error = decrypt_attachment_bytes(&envelope, "attachment/another/payload/v1")
        .expect_err("wrong context must be rejected");
    assert_eq!(error.code, AppErrorCode::Crypto);
}

#[cfg(not(windows))]
#[test]
fn versioned_envelope_has_no_plaintext_fallback_off_windows() {
    let error =
        encrypt_attachment_bytes(b"secret", CONTEXT).expect_err("no plaintext fallback exists");
    assert_eq!(error.code, AppErrorCode::UnsupportedPlatform);
}

#[cfg(windows)]
#[test]
fn tampered_header_or_ciphertext_is_rejected() {
    let envelope = encrypt_attachment_bytes(b"private attachment bytes", CONTEXT).expect("encrypt");

    let mut bad_magic = envelope.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(
        decrypt_attachment_bytes(&bad_magic, CONTEXT)
            .expect_err("magic")
            .code,
        AppErrorCode::Crypto
    );

    let mut bad_version = envelope.clone();
    bad_version[9] ^= 0x01;
    assert_eq!(
        decrypt_attachment_bytes(&bad_version, CONTEXT)
            .expect_err("version")
            .code,
        AppErrorCode::Crypto
    );

    let mut bad_context = envelope.clone();
    bad_context[28] ^= 0x01;
    assert_eq!(
        decrypt_attachment_bytes(&bad_context, CONTEXT)
            .expect_err("context")
            .code,
        AppErrorCode::Crypto
    );

    let mut bad_wrapped = envelope.clone();
    let wrapped_index = 28 + CONTEXT.len();
    bad_wrapped[wrapped_index] ^= 0xff;
    assert_eq!(
        decrypt_attachment_bytes(&bad_wrapped, CONTEXT)
            .expect_err("wrapped key")
            .code,
        AppErrorCode::Crypto
    );

    let mut bad_ciphertext = envelope;
    let last = bad_ciphertext.len() - 1;
    bad_ciphertext[last] ^= 0xff;
    assert_eq!(
        decrypt_attachment_bytes(&bad_ciphertext, CONTEXT)
            .expect_err("ciphertext")
            .code,
        AppErrorCode::Crypto
    );
}

#[cfg(windows)]
#[test]
fn malformed_lengths_and_contexts_are_rejected_before_decryption() {
    let envelope = encrypt_attachment_bytes(b"private attachment bytes", CONTEXT).expect("encrypt");
    for length in 0..28 {
        assert_eq!(
            decrypt_attachment_bytes(&envelope[..length], CONTEXT)
                .expect_err("truncated")
                .code,
            AppErrorCode::Crypto,
            "length {length}"
        );
    }

    let mut zero_context = envelope.clone();
    zero_context[10] = 0;
    zero_context[11] = 0;
    assert_eq!(
        decrypt_attachment_bytes(&zero_context, CONTEXT)
            .expect_err("zero context")
            .code,
        AppErrorCode::Crypto
    );

    let mut zero_wrapped = envelope;
    zero_wrapped[12] = 0;
    zero_wrapped[13] = 0;
    zero_wrapped[14] = 0;
    zero_wrapped[15] = 0;
    assert_eq!(
        decrypt_attachment_bytes(&zero_wrapped, CONTEXT)
            .expect_err("zero wrapped key")
            .code,
        AppErrorCode::Crypto
    );
}

#[cfg(windows)]
#[test]
fn invalid_contexts_are_refused_without_encrypting() {
    for context in ["", "with\ncontrol", &"x".repeat(513)] {
        assert_eq!(
            encrypt_attachment_bytes(b"private", context)
                .expect_err("invalid context")
                .code,
            AppErrorCode::Crypto
        );
    }
}
