use serde_json::json;
use zalo_rust::chat::{format_file_upload_error_vi, unwrap_upload_data_node};

#[test]
fn unwrap_upload_data_node_handles_plain_stringified_and_nested_payloads() {
    let plain = json!({
        "error_code": 0,
        "data": { "fileId": "12345", "fileUrl": "https://example.com/a.zip" }
    });
    assert_eq!(
        unwrap_upload_data_node(&plain)
            .get("fileId")
            .and_then(|v| v.as_str()),
        Some("12345")
    );

    let stringified = json!({
        "error_code": 0,
        "data": r#"{"fileId":"67890","fileUrl":"https://example.com/b.zip"}"#
    });
    assert_eq!(
        unwrap_upload_data_node(&stringified)
            .get("fileId")
            .and_then(|v| v.as_str()),
        Some("67890")
    );

    let nested = json!({
        "error_code": 0,
        "data": { "data": { "fileId": "99999" } }
    });
    assert_eq!(
        unwrap_upload_data_node(&nested)
            .get("fileId")
            .and_then(|v| v.as_str()),
        Some("99999")
    );
}

#[test]
fn file_upload_error_formatting_explains_blocked_extensions_size_limits_and_codes() {
    let exe_err = format_file_upload_error_vi(Some(114), "file rejected", "exe", 46 * 1024 * 1024);
    assert!(exe_err.contains(".exe"));
    assert!(exe_err.contains(".zip/.7z"));
    assert!(exe_err.contains("114"));

    let size_err =
        format_file_upload_error_vi(Some(120), "File size exceed limit", "zip", 120 * 1024 * 1024);
    assert!(size_err.contains("120.0 MB"));
    assert!(size_err.contains("120"));

    let generic_err = format_file_upload_error_vi(Some(500), "internal error", "pdf", 1024);
    assert!(generic_err.contains("mã 500"));
    assert!(generic_err.contains("internal error"));
}

#[test]
fn large_file_chunk_math_handles_boundaries_without_overflow() {
    let chunk_size: u64 = 1_048_576;
    assert_eq!(1u64.div_ceil(chunk_size).max(1), 1);
    assert_eq!(chunk_size.div_ceil(chunk_size).max(1), 1);
    assert_eq!((chunk_size + 1).div_ceil(chunk_size).max(1), 2);
    // ~45.5 MB installer
    assert_eq!((45u64 * chunk_size + 512_000).div_ceil(chunk_size).max(1), 46);
    assert_eq!((50u64 * chunk_size).div_ceil(chunk_size).max(1), 50);
}
