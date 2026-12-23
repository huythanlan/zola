use rusqlite::Connection;
use zalo_rust::chat::{
    is_raw_sender_id, message_footer_label, merge_thread_into, pick_best_sender_name,
    ChatMessage, Thread,
};
use zalo_rust::media::{
    build_winget_ffmpeg_ps_args, FfmpegInstallOutcome, FfmpegInstallState,
};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{MessageStore, StoredMessage};

// --- Task 1: Group member sender names ---

#[test]
fn raw_alphanumeric_sender_ids_are_rejected_and_real_names_prioritized() {
    assert!(is_raw_sender_id(""));
    assert!(is_raw_sender_id("0"));
    assert!(is_raw_sender_id("1234567890123456"));
    assert!(is_raw_sender_id("S0TD8LEUDUOU9N2SGCKOGV12"));
    assert!(is_raw_sender_id("JKEPKV056HG3U1UVB2HQT699"));
    assert!(is_raw_sender_id("LS39E6C336URJ09CRO2045AB"));
    assert!(is_raw_sender_id("Người dùng 12345"));

    assert!(!is_raw_sender_id("Nguyễn Văn A"));
    assert!(!is_raw_sender_id("Minh Anh"));
    assert!(!is_raw_sender_id("DevOps_Team"));

    let picked = pick_best_sender_name(&[
        "S0TD8LEUDUOU9N2SGCKOGV12",
        "1234567890",
        "Trần Minh Quân",
        "QuanTM",
    ]);
    assert_eq!(picked, Some("Trần Minh Quân"));
}

#[test]
fn sqlite_sender_profiles_persist_and_retroactively_heal_cached_messages() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_grp_1".into(),
            thread_id: "group_999".into(),
            sender_id: "888111222".into(),
            sender_name: "S0TD8LEUDUOU9N2SGCKOGV12".into(),
            text: "Chào cả nhóm!".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_000_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();

    let updated = store
        .upsert_sender_profiles(
            &[(
                "888111222".into(),
                "Lê Hoàng Nam".into(),
                "https://s120-ava-talk.zadn.vn/a/b/c.jpg".into(),
            )],
            1_700_000_010,
        )
        .unwrap();
    assert_eq!(updated, 1);

    let profiles = store.load_sender_profiles();
    assert_eq!(
        profiles.get("888111222"),
        Some(&(
            "Lê Hoàng Nam".to_string(),
            "https://s120-ava-talk.zadn.vn/a/b/c.jpg".to_string()
        ))
    );

    let mut thread = Thread {
        id: "999".into(),
        name: "Nhóm Test".into(),
        is_group: true,
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(thread.messages[0].sender, "Lê Hoàng Nam");
}

// --- Task 2: ffmpeg installer helper & state transitions ---

#[test]
fn ffmpeg_winget_command_is_hardcoded_and_install_states_transition() {
    let args = build_winget_ffmpeg_ps_args();
    let joined = args.join(" ");
    assert!(joined.contains("winget install --id Gyan.FFmpeg -e --accept-package-agreements --accept-source-agreements"));
    assert!(joined.contains("-Verb RunAs"));

    let mut state = FfmpegInstallState::Idle;
    assert_eq!(state, FfmpegInstallState::Idle);
    state = FfmpegInstallState::PromptOpen;
    assert_eq!(state, FfmpegInstallState::PromptOpen);
    state = FfmpegInstallState::Installing;
    let outcome = FfmpegInstallOutcome::UacCancelled;
    if outcome == FfmpegInstallOutcome::UacCancelled {
        state = FfmpegInstallState::Error("cancelled".into());
    }
    assert!(matches!(state, FfmpegInstallState::Error(_)));
}

// --- Task 3: Anti-Recall ---

#[test]
fn antirecall_preserves_text_and_media_across_reload_and_formats_footer() {
    assert_eq!(
        message_footer_label("16:47", false, true),
        "16:47 · Đã thu hồi"
    );
    assert_eq!(
        message_footer_label("16:47", true, true),
        "16:47 · (đã sửa) · Đã thu hồi"
    );

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    // Original photo + caption message arrives first
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_rec_1".into(),
            thread_id: "u_123".into(),
            sender_id: "u_123".into(),
            sender_name: "Bạn A".into(),
            text: "Ảnh tài liệu mật".into(),
            msg_type: "chat.photo".into(),
            ts: 1_700_000_001_000,
            is_outgoing: false,
            raw_json: r#"{"link_url":"https://example.invalid/doc.jpg","link_thumb":"https://example.invalid/thumb.jpg"}"#.into(),
        })
        .unwrap();

    // Recall / undo arrives later
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_rec_1".into(),
            thread_id: "u_123".into(),
            sender_id: "u_123".into(),
            sender_name: "Bạn A".into(),
            text: "[Tin nhắn đã thu hồi]".into(),
            msg_type: "chat.undo".into(),
            ts: 1_700_000_002_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();

    assert!(store.is_message_recalled("u_123", "m_rec_1"));

    let mut thread = Thread {
        id: "u_123".into(),
        name: "Bạn A".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert_eq!(thread.messages.len(), 1);
    let m = &thread.messages[0];
    assert!(m.recalled);
    assert_eq!(m.text, "Ảnh tài liệu mật");
    assert_eq!(
        m.link_url.as_deref(),
        Some("https://example.invalid/doc.jpg")
    );
    assert_eq!(m.kind, MessageKind::Photo);

    // Outgoing self-sent recall also preserves original text
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_out_1".into(),
            thread_id: "u_123".into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "Tin nhắn tôi tự thu hồi".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_003_000,
            is_outgoing: true,
            raw_json: "{}".into(),
        })
        .unwrap();
    store
        .mark_outgoing_recalled("u_123", "m_out_1", 1_700_000_003_000)
        .unwrap();
    assert!(store.is_message_recalled("u_123", "m_out_1"));

    let mut thread2 = Thread {
        id: "u_123".into(),
        name: "Bạn A".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread2, 50).unwrap();
    let out_m = thread2
        .messages
        .iter()
        .find(|x| x.id == "m_out_1")
        .expect("outgoing message preserved");
    assert!(out_m.recalled);
    assert_eq!(out_m.text, "Tin nhắn tôi tự thu hồi");
}

#[test]
fn legacy_db_without_is_recalled_column_migrates_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("legacy_v9.db");
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA user_version = 9;
             CREATE TABLE messages (
                 msg_id TEXT PRIMARY KEY,
                 thread_id TEXT NOT NULL,
                 sender_id TEXT,
                 sender_name TEXT,
                 text TEXT,
                 msg_type TEXT,
                 ts INTEGER,
                 is_outgoing INTEGER,
                 raw_json TEXT,
                 cli_msg_id TEXT NOT NULL DEFAULT '',
                 startup_snapshot_json TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE threads (
                 thread_id TEXT PRIMARY KEY,
                 name TEXT,
                 is_group INTEGER,
                 last_ts INTEGER,
                 vanish_duration_sec INTEGER NOT NULL DEFAULT 0,
                 vanish_started_at_sec INTEGER NOT NULL DEFAULT 0,
                 last_read_msg_id TEXT NOT NULL DEFAULT '',
                 contact_name INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE backup_media (
                 msg_id TEXT PRIMARY KEY
             );
             INSERT INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json)
             VALUES ('legacy_1', 'u_1', 'u_1', 'User', '[Đã thu hồi] Nội dung cũ', 'chat.text', 1700000000000, 0, '{}');",
        )
        .unwrap();
    }

    let store = MessageStore::open(db_path.to_str().unwrap()).unwrap();
    assert!(store.is_message_recalled("u_1", "legacy_1"));
    let mut thread = Thread {
        id: "u_1".into(),
        name: "User".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert_eq!(thread.messages.len(), 1);
    assert!(thread.messages[0].recalled);
    assert_eq!(thread.messages[0].text, "Nội dung cũ");

    // In-memory merge of incoming recall on existing message preserves original text
    let mut mem_thread = Thread {
        id: "u_1".into(),
        messages: vec![ChatMessage {
            id: "m_live".into(),
            text: "Nội dung live".into(),
            ts: 1_700_000_005_000,
            ..Default::default()
        }],
        ..Default::default()
    };
    merge_thread_into(
        &mut mem_thread,
        Thread {
            id: "u_1".into(),
            messages: vec![ChatMessage {
                id: "m_live".into(),
                text: "[Tin nhắn đã thu hồi]".into(),
                ts: 1_700_000_005_000,
                ..Default::default()
            }],
            ..Default::default()
        },
        false,
    );
    assert!(mem_thread.messages[0].recalled);
    assert_eq!(mem_thread.messages[0].text, "Nội dung live");
}

#[test]
fn delete_for_me_removes_across_reload_blocks_resurrection_and_hides_ghost_bubbles() {
    use zalo_rust::chat::is_empty_ghost_message;

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_del_1".into(),
            thread_id: "u_del".into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "Tin nhắn cần xóa".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_010_000,
            is_outgoing: true,
            raw_json: r#"{"cli_msg_id":"1700000010000"}"#.into(),
        })
        .unwrap();
    // Corrupt ghost row with empty body and no media metadata
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_ghost_1".into(),
            thread_id: "u_del".into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "   ".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_011_000,
            is_outgoing: true,
            raw_json: "{}".into(),
        })
        .unwrap();

    store.delete_message("u_del", "m_del_1", 1_700_000_010_000).unwrap();

    // Background sync / anti-recall must NOT resurrect a deleted-for-me message.
    let inserted = store
        .upsert_message(&StoredMessage {
            msg_id: "m_del_1".into(),
            thread_id: "u_del".into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "Tin nhắn cần xóa".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_010_000,
            is_outgoing: true,
            raw_json: r#"{"cli_msg_id":"1700000010000"}"#.into(),
        })
        .unwrap();
    assert!(!inserted);

    let mut thread = Thread {
        id: "u_del".into(),
        name: "Test".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert!(thread.messages.is_empty());

    let ghost = ChatMessage {
        text: "   ".into(),
        ..Default::default()
    };
    assert!(is_empty_ghost_message(&ghost));
    let recalled_empty = ChatMessage {
        text: "".into(),
        recalled: true,
        ..Default::default()
    };
    assert!(!is_empty_ghost_message(&recalled_empty));
}

#[test]
fn profile_lookup_keys_include_uid_and_global_id_and_never_persist_placeholder() {
    use zalo_rust::chat::{collect_profile_lookup_keys, is_numeric_uid};

    assert!(is_numeric_uid("3910832277430553325"));
    assert!(!is_numeric_uid("S0TD8LEUDUOU9N2SGCKOGV12"));

    let profile = serde_json::json!({
        "userId": "3910832277430553325",
        "globalId": "S0TD8LEUDUOU9N2SGCKOGV12",
        "displayName": "Nguyễn Minh Anh"
    });
    let keys = collect_profile_lookup_keys("3910832277430553325", &profile);
    assert!(keys.contains(&"3910832277430553325".to_string()));
    assert!(keys.contains(&"S0TD8LEUDUOU9N2SGCKOGV12".to_string()));

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    // Attempting to persist "Thành viên" or a raw ID must be ignored.
    let ignored = store
        .upsert_sender_profiles(
            &[
                ("12345".into(), "Thành viên".into(), String::new()),
                ("67890".into(), "S0TD8LEUDUOU9N2SGCKOGV12".into(), String::new()),
            ],
            1_700_000_020,
        )
        .unwrap();
    assert_eq!(ignored, 0);
    assert!(store.load_sender_profiles().is_empty());
}

#[test]
fn parse_decrypt_global_noise_ids_handles_stringified_and_nested_data() {
    use zalo_rust::chat::parse_decrypt_global_noise_ids_response;

    let gid = "LS39E6C336URJ09CRO20453MF7I6F4O0";
    let uid = "7052087451294242767";

    let stringified = serde_json::json!({
        "error_code": 0,
        "data": format!(r#"{{"{gid}":"{uid}"}}"#)
    });
    let m1 = parse_decrypt_global_noise_ids_response(&stringified);
    assert_eq!(m1.get(gid).map(String::as_str), Some(uid));

    let nested = serde_json::json!({
        "error_code": 0,
        "data": {
            "data": {
                gid: uid
            }
        }
    });
    let m2 = parse_decrypt_global_noise_ids_response(&nested);
    assert_eq!(m2.get(gid).map(String::as_str), Some(uid));
}

#[test]
fn social_profile_extracts_global_id_and_hydrates_group_global_id_messages() {
    use zalo_rust::feed::SocialUserProfile;

    let gid = "S0TD8LEUDUOU9N2SGCKOGV8GOLGROK80";
    let uid = "6226431055226803833";
    let p = SocialUserProfile::from_json(
        uid,
        &serde_json::json!({
            "userId": uid,
            "globalId": gid,
            "displayName": "Trần Khánh Linh",
            "avatar": "https://example.com/avatar.jpg"
        }),
    )
    .expect("parse social profile");
    assert_eq!(p.uid, uid);
    assert_eq!(p.global_id, gid);

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_gid_1".into(),
            thread_id: "g_mixue".into(),
            sender_id: gid.into(),
            sender_name: gid.into(),
            text: "Xin chào nhóm".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_030_000,
            is_outgoing: false,
            raw_json: r#"{"cli_msg_id":"1700000030000"}"#.into(),
        })
        .unwrap();

    // Cross-index both numeric UID and globalId (matching FetchGroupMembers).
    store
        .upsert_sender_profiles(
            &[
                (uid.into(), p.display_name.clone(), p.avatar_url.clone()),
                (gid.into(), p.display_name.clone(), p.avatar_url.clone()),
            ],
            1_700_000_031,
        )
        .unwrap();

    let profiles = store.load_sender_profiles();
    assert_eq!(
        profiles.get(gid).map(|(n, _)| n.as_str()),
        Some("Trần Khánh Linh")
    );
    assert_eq!(
        profiles.get(uid).map(|(n, _)| n.as_str()),
        Some("Trần Khánh Linh")
    );

    let mut thread = Thread {
        id: "g_mixue".into(),
        is_group: true,
        name: "Group".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(thread.messages[0].sender, "Trần Khánh Linh");
}

#[test]
fn zalo_group_reminder_cards_are_filtered_without_hiding_human_or_direct_zalo_messages() {
    use zalo_rust::chat::{
        effective_visible_preview, is_filtered_zalo_group_bot_message,
        is_filtered_zalo_group_bot_row, OaRichCard, ZALO_OFFICIAL_SYSTEM_UID,
    };
    use zalo_rust::message_model::MessageKind;

    let reminder_url = "https://res-zalo.zadn.vn/upload/media/2018/8/3/reminder_02_1533280000.jpg";
    let reminder_card = ChatMessage {
        id: "8611255793671".into(),
        sender: "Zalo".into(),
        text: "Thứ Sáu, 18 tháng 12 lúc 10:30".into(),
        kind: MessageKind::Link,
        link_url: Some(reminder_url.into()),
        link_thumb: Some(reminder_url.into()),
        link_src: Some("Hình ảnh Zalo".into()),
        oa_card: Some(OaRichCard {
            banner_thumb: Some(reminder_url.into()),
            title: Some("⏰ Check tin nhắn page".into()),
            description: Some("Thứ Sáu, 18 tháng 12 lúc 10:30".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let human_msg = ChatMessage {
        id: "8611255793672".into(),
        sender: "Nghiêm Như Quỳnh".into(),
        text: "Mọi người check đơn nhé".into(),
        kind: MessageKind::Text,
        ..Default::default()
    };
    let mut direct_zalo = reminder_card.clone();
    direct_zalo.wire_ref.sender = Some(serde_json::json!(ZALO_OFFICIAL_SYSTEM_UID));

    // Automated Zalo card inside a group IS filtered.
    assert!(is_filtered_zalo_group_bot_message(true, &reminder_card));
    // Human message in the same group is NOT filtered.
    assert!(!is_filtered_zalo_group_bot_message(true, &human_msg));
    // Official Zalo message in a 1-on-1 direct chat is NOT filtered.
    assert!(!is_filtered_zalo_group_bot_message(false, &direct_zalo));

    // Raw SQLite row classifier agrees.
    assert!(is_filtered_zalo_group_bot_row(
        true,
        false,
        "",
        "Zalo",
        "chat.webcontent",
        r#"{"oa_card":{"card_type":1}}"#,
    ));
    assert!(!is_filtered_zalo_group_bot_row(
        false,
        false,
        ZALO_OFFICIAL_SYSTEM_UID,
        "Zalo",
        "chat.list.action",
        "{}",
    ));
    assert!(!is_filtered_zalo_group_bot_row(
        true,
        false,
        "5848977232567095866",
        "Nghiêm Như Quỳnh",
        "chat.webcontent",
        r#"{"link_url":"https://example.com"}"#,
    ));

    // Effective sidebar preview skips trailing Zalo reminder cards when enabled.
    let thread = Thread {
        id: "8365865923653551368".into(),
        is_group: true,
        messages: vec![human_msg.clone(), reminder_card.clone()],
        ..Default::default()
    };
    assert_eq!(
        effective_visible_preview(&thread, true).map(|m| m.id.as_str()),
        Some("8611255793672")
    );
    assert_eq!(
        effective_visible_preview(&thread, false).map(|m| m.id.as_str()),
        Some("8611255793671")
    );
}

#[test]
fn recalled_then_deleted_for_me_cloud_image_never_resurrects_on_restart_or_resync() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let cloud_tid = "5216780870175556980";
    let srv_id = "8610347226062";
    let cli_id = "1797528822982";

    // 1. Store an image message in "Cloud của tôi" and a normal text message before it.
    store
        .upsert_message(&StoredMessage {
            msg_id: "8610347226001".into(),
            thread_id: cloud_tid.into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "Ghi chú cũ".into(),
            msg_type: "chat.text".into(),
            ts: 1_797_528_000_000,
            is_outgoing: true,
            raw_json: r#"{"cli_msg_id":"1797528000001"}"#.into(),
        })
        .unwrap();
    store
        .upsert_message(&StoredMessage {
            msg_id: srv_id.into(),
            thread_id: cloud_tid.into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "[Hình ảnh]".into(),
            msg_type: "chat.photo".into(),
            ts: 1_797_528_823_000,
            is_outgoing: true,
            raw_json: format!(
                r#"{{"cli_msg_id":"{cli_id}","link_url":"https://example.com/p.jpg","link_thumb":"https://example.com/t.jpg"}}"#
            ),
        })
        .unwrap();

    // 2. Recall it (anti-recall preserves it).
    store
        .mark_outgoing_recalled(cloud_tid, srv_id, 1_797_528_823_000)
        .unwrap();
    assert!(store.is_message_recalled(cloud_tid, srv_id));

    // 3. User clicks "Xóa chỉ ở phía tôi" -> unconditional local delete + tombstones for all aliases.
    store
        .delete_message_with_aliases(cloud_tid, srv_id, cli_id, 1_797_528_823_000)
        .unwrap();

    // 4. Simulate re-login history/Cloud re-sync trying to re-insert by server ID, cli_msg_id, and out_<cli_id>.
    for alias_id in [srv_id.to_string(), cli_id.to_string(), format!("out_{cli_id}")] {
        let reinserted = store
            .upsert_message(&StoredMessage {
                msg_id: alias_id,
                thread_id: cloud_tid.into(),
                sender_id: "0".into(),
                sender_name: "Tôi".into(),
                text: "[Hình ảnh]".into(),
                msg_type: "chat.photo".into(),
                ts: 1_797_528_823_000,
                is_outgoing: true,
                raw_json: format!(r#"{{"cli_msg_id":"{cli_id}"}}"#),
            })
            .unwrap();
        assert!(!reinserted, "deleted message must not resurrect on re-sync");
    }

    // 5. Simulate full app restart (hydrate from SQLite).
    let mut thread = Thread {
        id: cloud_tid.into(),
        name: "Cloud của tôi (Lưu trữ)".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 50).unwrap();
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(thread.messages[0].id, "8610347226001");
    assert_eq!(thread.preview, "Ghi chú cũ");
}

#[test]
fn unified_tombstone_layer_blocks_resurrection_across_memory_sync_group_variants_and_media_signatures()
{
    use zalo_rust::message_model::MessageKind;
    use zalo_rust::store::{
        filter_deleted_from_threads, record_tombstone_in_map, DeletedMessageTombstones,
    };

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let group_bare = "900000000000000001";
    let group_prefixed = "group_900000000000000001";
    let photo_ts = 1_750_000_000_000_i64;

    // 1. Delete a recalled photo message in a group chat via SQLite tombstone layer.
    store
        .delete_message_with_aliases_and_kind(
            group_bare,
            "10000000001",
            "1750000000001",
            photo_ts,
            MessageKind::Photo,
        )
        .unwrap();

    // 2. Simulate app restart / re-login loading tombstones from SQLite into GUI memory.
    let mut tombstones: DeletedMessageTombstones = store.load_deleted_tombstones();

    // 3. Simulate in-memory sync/Cloud/WS re-delivering the deleted photo under a
    //    prefixed group ID, different server ID, and missing cli_msg_id.
    let mut incoming = vec![Thread {
        id: group_prefixed.into(),
        is_group: true,
        preview: "[Hình ảnh]".into(),
        messages: vec![
            ChatMessage {
                id: "10000000000".into(),
                text: "Tin nhắn hợp lệ trước đó".into(),
                ts: photo_ts - 10_000,
                kind: MessageKind::Text,
                ..Default::default()
            },
            ChatMessage {
                id: "99999999999".into(), // different synthetic ID from server/sync
                client_message_id: String::new(), // lost cli_msg_id after recall/expiry
                text: "[Hình ảnh]".into(),
                ts: photo_ts,
                kind: MessageKind::Photo,
                ..Default::default()
            },
        ],
        ..Default::default()
    }];

    let dropped = filter_deleted_from_threads(&mut incoming, &tombstones);
    assert_eq!(dropped, 1);
    assert_eq!(incoming[0].messages.len(), 1);
    assert_eq!(incoming[0].messages[0].id, "10000000000");
    assert_eq!(incoming[0].preview, "Tin nhắn hợp lệ trước đó");

    // 4. Synchronous in-memory tombstone record also blocks same-session race before DB write finishes.
    record_tombstone_in_map(
        &mut tombstones,
        "111222333",
        "20000000001",
        "1750000000099",
        photo_ts + 5000,
        MessageKind::Text,
    );
    let mut dm = vec![Thread {
        id: "111222333".into(),
        messages: vec![ChatMessage {
            id: "out_1750000000099".into(),
            text: "Should stay gone".into(),
            ts: photo_ts + 5000,
            kind: MessageKind::Text,
            ..Default::default()
        }],
        ..Default::default()
    }];
    assert_eq!(filter_deleted_from_threads(&mut dm, &tombstones), 1);
    assert!(dm[0].messages.is_empty());
    assert!(dm[0].preview.is_empty());
}
