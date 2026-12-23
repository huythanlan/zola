use std::time::Duration;

use zalo_rust::session::{
    classify_anyhow_error, AuthError, ErrorRetryability, NetError, ProtocolError, SessionError,
    SessionStatus,
};
use zalo_rust::socket::{
    connection_state, next_reconnect_delay_with_jitter, reset_connection_state, WsConnectionState,
};
use zalo_rust::store::{MessageStore, StoreError};

#[test]
fn typed_errors_classify_retryable_vs_expired_vs_fatal() {
    let timeout_err: anyhow::Error = NetError::Timeout("ws connect".into()).into();
    assert_eq!(
        classify_anyhow_error(&timeout_err),
        ErrorRetryability::Retryable
    );
    assert_eq!(
        SessionStatus::from_error(&timeout_err),
        SessionStatus::Unreachable
    );

    let http_503: anyhow::Error = NetError::HttpStatus {
        status: 503,
        detail: "unavailable".into(),
    }
    .into();
    assert_eq!(
        classify_anyhow_error(&http_503),
        ErrorRetryability::Retryable
    );

    let http_401: anyhow::Error = NetError::HttpStatus {
        status: 401,
        detail: String::new(),
    }
    .into();
    assert_eq!(
        classify_anyhow_error(&http_401),
        ErrorRetryability::SessionExpired
    );
    assert_eq!(SessionStatus::from_error(&http_401), SessionStatus::Expired);

    let auth_expired: anyhow::Error = AuthError::Expired {
        code: 600,
        message: "expired".into(),
    }
    .into();
    assert_eq!(
        classify_anyhow_error(&auth_expired),
        ErrorRetryability::SessionExpired
    );
    assert_eq!(
        SessionStatus::from_error(&auth_expired),
        SessionStatus::Expired
    );

    let auth_rejected: anyhow::Error = AuthError::Rejected {
        code: 999,
        message: "bad param".into(),
    }
    .into();
    assert_eq!(
        classify_anyhow_error(&auth_rejected),
        ErrorRetryability::Fatal
    );
    assert_eq!(
        SessionStatus::from_error(&auth_rejected),
        SessionStatus::Unreachable
    );

    let session_3002: anyhow::Error = SessionError::new(3002, "worker not found").into();
    assert_eq!(
        classify_anyhow_error(&session_3002),
        ErrorRetryability::Retryable
    );

    let proto_err: anyhow::Error = ProtocolError::DecryptFailed("bad tag".into()).into();
    assert_eq!(classify_anyhow_error(&proto_err), ErrorRetryability::Fatal);
}

#[test]
fn store_error_distinguishes_busy_retryable_from_fatal_and_memory_db_opens() {
    let busy = StoreError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
        Some("database is locked".into()),
    ));
    assert!(busy.is_retryable());

    let fatal = StoreError::UnsupportedSchema(999);
    assert!(!fatal.is_retryable());
    assert!(fatal.to_string().contains("999"));

    let store = MessageStore::open(":memory:").expect("in-memory store should open");
    assert_eq!(store.list_message_edits("missing").len(), 0);
}

#[test]
fn reconnect_delay_with_jitter_is_bounded_and_resets_after_healthy_session() {
    for seed in [0u64, 25, 50, 75, 100] {
        let (delay, next) = next_reconnect_delay_with_jitter(4, None, seed);
        assert_eq!(next, 8);
        assert!(delay >= Duration::from_secs(4));
        assert!(delay <= Duration::from_secs(5));
    }

    let (capped, next_capped) = next_reconnect_delay_with_jitter(30, None, 100);
    assert_eq!(next_capped, 30);
    assert_eq!(capped, Duration::from_secs(30));

    let (reset_delay, reset_next) =
        next_reconnect_delay_with_jitter(16, Some(Duration::from_secs(15)), 50);
    assert_eq!(reset_next, 2);
    assert!(reset_delay >= Duration::from_secs(1));
    assert!(reset_delay <= Duration::from_millis(1250));

    reset_connection_state();
    assert_eq!(connection_state(), WsConnectionState::Disconnected);
}
