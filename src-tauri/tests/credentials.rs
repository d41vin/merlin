use merlin::security::credentials::CredentialReference;
use uuid::Uuid;

#[test]
fn credential_reference_parser_is_strict_and_versioned() {
    let preflight = CredentialReference::new_random();
    let parsed = CredentialReference::parse(preflight.as_str()).expect("canonical reference");
    assert_eq!(parsed, preflight);
    assert_eq!(
        CredentialReference::parse_preflight(preflight.as_str()).expect("preflight reference"),
        preflight
    );

    let production = CredentialReference::new_production();
    assert!(production.as_str().starts_with("merlin:credential:"));
    assert_eq!(
        CredentialReference::parse(production.as_str()).expect("canonical production"),
        production
    );
    assert_eq!(
        CredentialReference::parse_production(production.as_str()).expect("production reference"),
        production
    );

    let non_v4 = format!("merlin-preflight:credential:{}", Uuid::nil());
    let uppercase = preflight.as_str().to_ascii_uppercase();
    for invalid in [
        String::new(),
        "credential:test".to_owned(),
        "merlin-preflight:credential:not-a-uuid".to_owned(),
        non_v4,
        uppercase,
        format!("{} ", preflight.as_str()),
        format!("{}/extra", preflight.as_str()),
        " merlin-preflight:credential:00000000-0000-4000-8000-000000000000".to_owned(),
        "merlin:credential:not-a-uuid".to_owned(),
        format!("merlin:credential:{}", Uuid::nil()),
    ] {
        assert!(
            CredentialReference::parse(&invalid).is_err(),
            "invalid reference accepted"
        );
    }

    assert!(CredentialReference::parse_production(preflight.as_str()).is_err());
    assert!(CredentialReference::parse_preflight(production.as_str()).is_err());
}

#[cfg(windows)]
#[test]
fn windows_credential_manager_round_trip_keeps_synthetic_secret_out_of_sqlite() {
    use merlin::db::AppDatabase;
    use merlin::error::AppErrorCode;
    use merlin::security::credentials::{
        delete_preflight_secret, delete_production_secret, get_preflight_secret,
        get_production_secret, set_preflight_secret, set_production_secret,
    };
    use rusqlite::Connection;
    use zeroize::Zeroizing;

    struct DeleteOnDrop(CredentialReference, bool);
    impl Drop for DeleteOnDrop {
        fn drop(&mut self) {
            let _ = if self.1 {
                delete_production_secret(&self.0)
            } else {
                delete_preflight_secret(&self.0)
            };
        }
    }

    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("database");

    let preflight_reference = CredentialReference::new_random();
    let _preflight_guard = DeleteOnDrop(preflight_reference.clone(), false);
    let preflight_secret = Zeroizing::new(format!(
        "synthetic-preflight-secret-{}-not-a-real-credential",
        Uuid::new_v4()
    ));
    set_preflight_secret(&preflight_reference, preflight_secret.as_str())
        .expect("set synthetic preflight credential");
    let loaded = get_preflight_secret(&preflight_reference).expect("read synthetic credential");
    assert_eq!(loaded.as_str(), preflight_secret.as_str());
    drop(loaded);

    let production_reference = CredentialReference::new_production();
    let _production_guard = DeleteOnDrop(production_reference.clone(), true);
    let production_secret = Zeroizing::new(format!(
        "synthetic-production-secret-{}-not-a-real-credential",
        Uuid::new_v4()
    ));
    set_production_secret(&production_reference, production_secret.as_str())
        .expect("set synthetic production credential");
    let loaded = get_production_secret(&production_reference).expect("read production credential");
    assert_eq!(loaded.as_str(), production_secret.as_str());
    drop(loaded);
    assert_eq!(
        set_production_secret(&preflight_reference, production_secret.as_str())
            .expect_err("preflight reference accepted by production setter")
            .code,
        AppErrorCode::InvalidCredentialReference
    );

    database
        .save_credential_reference_for_proof(&production_reference)
        .expect("persist reference only");

    let connection = Connection::open(database.file_path()).expect("inspect SQLite values");
    let mut statement = connection
        .prepare("SELECT key, value_json FROM settings")
        .expect("settings query");
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .expect("settings rows");
    let mut found_reference = false;
    for row in rows {
        let (key, value) = row.expect("settings row");
        assert!(!key.contains(production_secret.as_str()));
        assert!(!value.contains(production_secret.as_str()));
        found_reference |= value.contains(production_reference.as_str());
    }
    assert!(found_reference, "non-secret reference was not persisted");
    drop(statement);
    drop(connection);

    for secret in [preflight_secret.as_str(), production_secret.as_str()] {
        for suffix in ["", "-wal"] {
            let mut artifact = database.file_path().as_os_str().to_os_string();
            artifact.push(suffix);
            let artifact = std::path::PathBuf::from(artifact);
            if artifact.exists() {
                let bytes = std::fs::read(&artifact).expect("read SQLite proof artifact");
                assert!(!contains_bytes(&bytes, secret.as_bytes()));
            }
        }
    }

    delete_production_secret(&production_reference)
        .expect("delete synthetic production credential");
    let error =
        get_production_secret(&production_reference).expect_err("deleted credential returned");
    assert_eq!(error.code, AppErrorCode::CredentialNotFound);

    delete_preflight_secret(&preflight_reference).expect("delete synthetic preflight credential");
    let error =
        get_preflight_secret(&preflight_reference).expect_err("deleted credential returned");
    assert_eq!(error.code, AppErrorCode::CredentialNotFound);
}

#[cfg(windows)]
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}
