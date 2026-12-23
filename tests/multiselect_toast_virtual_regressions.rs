use zalo_rust::chat::ChatMessage;
use zalo_rust::multi_select::{
    compute_virtual_window, format_selected_messages_for_copy, intervals_overlap, range_select_ids,
};
use zalo_rust::os_notify::{build_windows_toast_xml, escape_xml_text, WINDOWS_AUMID};

#[test]
fn range_select_and_marquee_overlap_behave_correctly() {
    let ids = vec!["m1".into(), "m2".into(), "m3".into(), "m4".into(), "m5".into()];
    assert_eq!(range_select_ids(&ids, "m2", "m4"), vec!["m2", "m3", "m4"]);
    assert_eq!(range_select_ids(&ids, "m4", "m2"), vec!["m2", "m3", "m4"]);
    assert_eq!(range_select_ids(&ids, "missing", "m3"), vec!["m3"]);
    assert!(range_select_ids(&ids, "m1", "missing").is_empty());

    assert!(intervals_overlap(10.0, 50.0, 40.0, 90.0));
    assert!(intervals_overlap(90.0, 40.0, 50.0, 10.0)); // reversed drag direction
    assert!(!intervals_overlap(10.0, 20.0, 25.0, 40.0));
}

#[test]
fn format_selected_messages_orders_chronologically() {
    let m2 = ChatMessage {
        id: "m2".into(),
        sender: "Lan".into(),
        text: "Tin thứ hai".into(),
        time: "10:02".into(),
        ts: 2000,
        is_outgoing: false,
        ..Default::default()
    };
    let m1 = ChatMessage {
        id: "m1".into(),
        sender: "Tôi".into(),
        text: "Tin thứ nhất".into(),
        time: "10:01".into(),
        ts: 1000,
        is_outgoing: true,
        ..Default::default()
    };

    assert_eq!(format_selected_messages_for_copy(&[&m1]), "Tin thứ nhất");
    assert_eq!(
        format_selected_messages_for_copy(&[&m2, &m1]),
        "[10:01] Tôi: Tin thứ nhất\n[10:02] Lan: Tin thứ hai"
    );
    assert!(format_selected_messages_for_copy(&[]).is_empty());
}

#[test]
fn virtual_window_handles_empty_single_and_large_chats() {
    let empty = compute_virtual_window(&[], 0.0, 600.0, 200.0);
    assert_eq!(empty.first_idx, 0);
    assert_eq!(empty.last_idx_excl, 0);
    assert_eq!(empty.top_spacer_h, 0.0);
    assert_eq!(empty.bottom_spacer_h, 0.0);

    let single = compute_virtual_window(&[80.0], 0.0, 600.0, 200.0);
    assert_eq!(single.first_idx, 0);
    assert_eq!(single.last_idx_excl, 1);

    let heights = vec![50.0_f32; 5000];
    let total = 5000.0 * 50.0;
    let win = compute_virtual_window(&heights, 100_000.0, 600.0, 200.0);
    let rendered = win.last_idx_excl - win.first_idx;
    assert!(rendered < 30, "expected culled window, got {rendered}");
    let rendered_h = rendered as f32 * 50.0;
    assert!((win.top_spacer_h + rendered_h + win.bottom_spacer_h - total).abs() < 0.01);
}

#[test]
fn native_windows_toast_xml_escapes_and_uses_zola_aumid() {
    assert_eq!(WINDOWS_AUMID, "Zola.Desktop");
    assert_eq!(
        escape_xml_text(r#"A & <B> "C" 'D'"#),
        "A &amp; &lt;B&gt; &quot;C&quot; &apos;D&apos;"
    );
    let xml = build_windows_toast_xml(
        "Alice <script>",
        "Hello & \"world\"",
        Some("file:///C:/Users/Test/AppData/Local/zola/zola_toast_icon.png"),
    );
    assert!(xml.contains("Alice &lt;script&gt;"));
    assert!(xml.contains("Hello &amp; &quot;world&quot;"));
    assert!(xml.contains("ms-winsoundevent:Notification.Default"));
    assert!(xml.contains("appLogoOverride"));
}

fn srgb_lum(r: u8, g: u8, b: u8) -> f32 {
    let ch = |v: u8| {
        let vf = v as f32 / 255.0;
        if vf <= 0.04045 {
            vf / 12.92
        } else {
            ((vf + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let la = srgb_lum(a.0, a.1, a.2);
    let lb = srgb_lum(b.0, b.1, b.2);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn midnight_slate_dark_and_clean_paper_light_meet_wcag_aa() {
    // Dark mode: Midnight Slate
    let d_in = (0x1B, 0x22, 0x30);
    let d_out = (0x1E, 0x3A, 0x5F);
    let d_text = (0xED, 0xF1, 0xF7);
    let d_muted_in = (0x8A, 0x97, 0xAB);
    let d_muted_out = (0xC2, 0xD4, 0xEB);
    let d_link = (0x9F, 0xD0, 0xFF);
    let d_btn = (0x1D, 0x61, 0xD1);
    let d_btn_fg = (0xF4, 0xF7, 0xFB);

    assert!(contrast(d_text, d_in) >= 4.5);
    assert!(contrast(d_muted_in, d_in) >= 4.5);
    assert!(contrast(d_link, d_in) >= 4.5);
    assert!(contrast(d_text, d_out) >= 4.5);
    assert!(contrast(d_muted_out, d_out) >= 4.5);
    assert!(contrast(d_link, d_out) >= 4.5);
    assert!(contrast(d_btn_fg, d_btn) >= 4.5);

    // Light mode: Clean Paper
    let l_in = (0xFF, 0xFF, 0xFF);
    let l_out = (0xDC, 0xEB, 0xFF);
    let l_text = (0x16, 0x1B, 0x24);
    let l_muted_in = (0x60, 0x6D, 0x82);
    let l_muted_out = (0x42, 0x5B, 0x7E);
    let l_link = (0x0B, 0x4B, 0xB3);
    let l_btn = (0x18, 0x64, 0xD8);

    assert!(contrast(l_text, l_in) >= 4.5);
    assert!(contrast(l_muted_in, l_in) >= 4.5);
    assert!(contrast(l_link, l_in) >= 4.5);
    assert!(contrast(l_text, l_out) >= 4.5);
    assert!(contrast(l_muted_out, l_out) >= 4.5);
    assert!(contrast(l_link, l_out) >= 4.5);
    assert!(contrast(l_in, l_btn) >= 4.5);
}

#[test]
fn auto_enter_drag_select_threshold_text_promotion_scrollbar_and_reversible_sweep() {
    use std::collections::HashSet;
    use zalo_rust::multi_select::{
        apply_reversible_sweep, compute_auto_scroll_delta, is_in_scrollbar_guard,
        should_exit_empty_multiselect, should_promote_drag_to_multiselect,
    };

    // Short click (< 6px) must NOT auto-enter multi-select.
    assert!(!should_promote_drag_to_multiselect(100.0, 100.0, 102.0, 103.0, None));
    // Drag >= 6px on empty canvas/gutter auto-enters multi-select.
    assert!(should_promote_drag_to_multiselect(100.0, 100.0, 100.0, 108.0, None));
    // Drag horizontally inside a text bubble stays in normal text selection.
    assert!(!should_promote_drag_to_multiselect(
        100.0,
        110.0,
        180.0,
        112.0,
        Some((100.0, 130.0)),
    ));
    // Drag vertically outside the text bubble promotes to multi-select.
    assert!(should_promote_drag_to_multiselect(
        100.0,
        110.0,
        105.0,
        145.0,
        Some((100.0, 130.0)),
    ));

    // Scrollbar guard excludes right 16px strip.
    assert!(is_in_scrollbar_guard(790.0, 800.0));
    assert!(!is_in_scrollbar_guard(780.0, 800.0));

    // Edge auto-scroll triggers only near top/bottom hot zones.
    assert!(compute_auto_scroll_delta(10.0, 0.0, 600.0) < 0.0);
    assert!(compute_auto_scroll_delta(590.0, 0.0, 600.0) > 0.0);
    assert_eq!(compute_auto_scroll_delta(300.0, 0.0, 600.0), 0.0);

    // Full-width reversible content-Y sweep (down then back up).
    let rows = vec![
        ("m1".to_string(), 0.0, 50.0),
        ("m2".to_string(), 55.0, 105.0),
        ("m3".to_string(), 110.0, 160.0),
    ];
    let base = HashSet::new();
    let swept_down = apply_reversible_sweep(&base, &rows, 20.0, 130.0);
    assert_eq!(swept_down.len(), 3);
    assert!(swept_down.contains("m1") && swept_down.contains("m2") && swept_down.contains("m3"));
    let swept_back = apply_reversible_sweep(&base, &rows, 20.0, 70.0);
    assert_eq!(swept_back.len(), 2);
    assert!(swept_back.contains("m1") && swept_back.contains("m2") && !swept_back.contains("m3"));

    // Empty release exits multi-select cleanly.
    assert!(should_exit_empty_multiselect(0));
    assert!(!should_exit_empty_multiselect(1));
}

#[test]
fn burst_spam_100_outgoing_messages_and_midframe_mutation_stay_safe_and_fast() {
    use zalo_rust::chat::Thread;
    use zalo_rust::multi_select::{compute_virtual_window, estimate_message_row_height};
    use zalo_rust::store::{
        filter_deleted_from_thread, record_tombstone_in_map, DeletedMessageTombstones,
    };

    let start = std::time::Instant::now();
    let mut thread = Thread {
        id: "stress_tid".into(),
        name: "Stress".into(),
        ..Default::default()
    };
    let mut tombstones = DeletedMessageTombstones::new();

    for i in 0..100 {
        let mid = format!("srv_{i}");
        let cli = format!("{}", 1_750_000_000_000_u64 + i);
        thread.messages.push(ChatMessage {
            id: mid.clone(),
            client_message_id: cli.clone(),
            sender: "Tôi".into(),
            text: format!("spam message #{i}"),
            time: "12:00".into(),
            is_outgoing: true,
            ts: 1_750_000_000_000_i64 + i as i64,
            ..Default::default()
        });
        if i % 10 == 0 {
            record_tombstone_in_map(
                &mut tombstones,
                "stress_tid",
                &mid,
                &cli,
                1_750_000_000_000_i64 + i as i64,
                zalo_rust::message_model::MessageKind::Text,
            );
        }
        let _ = filter_deleted_from_thread(&mut thread, &tombstones);
        let heights: Vec<f32> = thread
            .messages
            .iter()
            .map(|m| estimate_message_row_height(m, 420.0))
            .collect();
        let win = compute_virtual_window(&heights, 2500.0, 600.0, 420.0);
        assert!(win.first_idx <= win.last_idx_excl);
        assert!(win.last_idx_excl <= thread.messages.len());
    }

    let elapsed = start.elapsed();
    assert_eq!(thread.messages.len(), 90);
    assert!(
        elapsed.as_millis() < 500,
        "100-message burst took too long: {elapsed:?}"
    );
}

#[test]
fn bulk_delete_and_recall_on_17_selected_messages_persist_tombstones_and_filter_eligible() {
    use zalo_rust::chat::Thread;
    use zalo_rust::message_model::MessageKind;
    use zalo_rust::store::{
        filter_deleted_from_thread, MessageStore, StoredMessage,
    };

    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let tid = "bulk_tid_01";
    let mut selected: Vec<ChatMessage> = Vec::new();

    for i in 0..17 {
        let mid = format!("bm_{i}");
        let cli = format!("{}", 1_760_000_000_000_u64 + i);
        let is_out = i % 2 == 0;
        let recalled = i == 0; // 1 already-recalled outgoing message
        store
            .upsert_message(&StoredMessage {
                msg_id: mid.clone(),
                thread_id: tid.into(),
                sender_id: if is_out { "0".into() } else { "999".into() },
                sender_name: if is_out { "Tôi".into() } else { "Bạn".into() },
                text: format!("Msg {i}"),
                msg_type: "chat.text".into(),
                ts: 1_760_000_000_000_i64 + i as i64,
                is_outgoing: is_out,
                raw_json: format!(r#"{{"cli_msg_id":"{cli}"}}"#),
            })
            .unwrap();
        selected.push(ChatMessage {
            id: mid,
            client_message_id: cli,
            text: format!("Msg {i}"),
            is_outgoing: is_out,
            recalled,
            ts: 1_760_000_000_000_i64 + i as i64,
            kind: MessageKind::Text,
            ..Default::default()
        });
    }

    // Recall eligibility: outgoing & not already recalled (9 outgoing - 1 already recalled = 8).
    let recallable: Vec<&ChatMessage> = selected
        .iter()
        .filter(|m| m.is_outgoing && !m.recalled)
        .collect();
    assert_eq!(recallable.len(), 8);

    // Bulk DeleteForMe tombstones all 17 messages permanently.
    for m in &selected {
        store
            .delete_message_with_aliases_and_kind(tid, &m.id, &m.client_message_id, m.ts, m.kind)
            .unwrap();
    }
    let tombstones = store.load_deleted_tombstones();
    let mut reloaded = Thread {
        id: tid.into(),
        name: "Bulk".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut reloaded, 50).unwrap();
    assert!(reloaded.messages.is_empty());

    // Re-sync trying to push all 17 back in memory is dropped completely.
    reloaded.messages = selected;
    let dropped = filter_deleted_from_thread(&mut reloaded, &tombstones);
    assert_eq!(dropped, 17);
    assert!(reloaded.messages.is_empty());
}

#[test]
fn scroll_anchor_preserves_reading_position_on_resize_and_above_anchor_growth() {
    use zalo_rust::multi_select::{
        compute_auto_scroll_delta_dt, index_range_select, resolve_anchor_scroll_offset,
        ScrollAnchor,
    };
    use std::collections::HashSet;

    let ids: Vec<String> = (0..500).map(|i| format!("msg_{i}")).collect();
    let heights_narrow: Vec<f32> = (0..500).map(|i| if i % 10 == 0 { 240.0 } else { 70.0 }).collect();
    let anchor = ScrollAnchor::Message {
        msg_id: "msg_250".into(),
        offset_from_top: 18.0,
    };

    // Simulate maximize (shorter wrapped heights) and restore (back to narrow).
    let heights_wide: Vec<f32> = (0..500).map(|i| if i % 10 == 0 { 240.0 } else { 52.0 }).collect();
    let off_wide = resolve_anchor_scroll_offset(&anchor, &ids, &heights_wide, 900.0).unwrap();
    let expected_wide_y: f32 = heights_wide[..250].iter().sum();
    assert!((off_wide - (expected_wide_y - 18.0)).abs() < 0.01);

    let off_restored = resolve_anchor_scroll_offset(&anchor, &ids, &heights_narrow, 600.0).unwrap();
    let expected_narrow_y: f32 = heights_narrow[..250].iter().sum();
    assert!((off_restored - (expected_narrow_y - 18.0)).abs() < 0.01);

    // Above-anchor height growth (+220px on msg_100) shifts scroll offset by exactly +220px.
    let mut heights_grown = heights_narrow.clone();
    heights_grown[100] += 220.0;
    let off_grown = resolve_anchor_scroll_offset(&anchor, &ids, &heights_grown, 600.0).unwrap();
    assert!((off_grown - (off_restored + 220.0)).abs() < 0.01);

    // Anchor::Bottom stays pinned to max scroll across viewport height changes.
    let bot_off = resolve_anchor_scroll_offset(&ScrollAnchor::Bottom, &ids, &heights_narrow, 720.0).unwrap();
    let total_narrow: f32 = heights_narrow.iter().sum();
    assert!((bot_off - (total_narrow - 720.0)).abs() < 0.01);

    // Index-anchored range select never selects unrelated offscreen rows.
    let base = HashSet::new();
    let sel = index_range_select(&base, &ids, "msg_252", "msg_249");
    assert_eq!(sel.len(), 4);
    assert!(sel.contains("msg_249") && sel.contains("msg_252") && !sel.contains("msg_100"));

    // Middle of viewport produces strictly 0.0 auto-scroll delta; edges are dt-clamped.
    assert_eq!(compute_auto_scroll_delta_dt(300.0, 0.0, 600.0, 0.016), 0.0);
    let up = compute_auto_scroll_delta_dt(5.0, 0.0, 600.0, 0.05);
    assert!(up < 0.0 && up.abs() <= 24.01);
    let down = compute_auto_scroll_delta_dt(595.0, 0.0, 600.0, 0.5); // huge lag frame still clamped!
    assert!(down > 0.0 && down <= 24.01);
}

#[test]
fn virtual_prefix_sum_loop_eliminates_blank_void_and_cutoff_under_wrong_estimates() {
    use zalo_rust::multi_select::{
        build_prefix_sums, clamp_no_blank_void, find_first_visible_idx, remaining_height_sum,
        should_stop_virtual_render, VIRTUAL_OVERSCAN_PX,
    };

    let n = 500usize;
    let actual_heights: Vec<f32> = (0..n)
        .map(|i| match i % 5 {
            0 => 40.0,
            1 => 58.0,
            2 => 72.0,
            3 => 95.0,
            _ => 120.0,
        })
        .collect();
    let viewport_h = 600.0_f32;

    for factor in [3.0_f32, 1.0 / 3.0] {
        let est_heights: Vec<f32> = actual_heights.iter().map(|h| h * factor).collect();
        let prefix = build_prefix_sums(&est_heights);
        let est_total = prefix[n];
        let max_scroll = (est_total - viewport_h).max(0.0);

        for pct in [0.0_f32, 0.25, 0.50, 0.75, 1.0] {
            let vp_min = max_scroll * pct;
            let vp_max = vp_min + viewport_h;
            let first_idx = find_first_visible_idx(&prefix, (vp_min - VIRTUAL_OVERSCAN_PX).max(0.0));
            let top_spacer = prefix[first_idx];

            let mut cursor_y = top_spacer;
            let mut last_rendered = first_idx;
            for pos in first_idx..n {
                last_rendered = pos + 1;
                cursor_y += actual_heights[pos];
                if should_stop_virtual_render(cursor_y, vp_max, VIRTUAL_OVERSCAN_PX) {
                    break;
                }
            }
            let bottom_spacer = remaining_height_sum(&prefix, last_rendered);

            // Either real cursor filled past viewport + overscan, OR we hit the final row.
            if last_rendered < n {
                assert!(
                    cursor_y >= vp_max + VIRTUAL_OVERSCAN_PX,
                    "cut-off under factor={factor} pct={pct}: cursor_y={cursor_y} < {}",
                    vp_max + VIRTUAL_OVERSCAN_PX
                );
            } else {
                // Zero-blank-void guard clamps any shortfall cleanly.
                if let Some(clamped) = clamp_no_blank_void(cursor_y, vp_min, viewport_h) {
                    assert!(clamped >= 0.0);
                    assert!(cursor_y <= clamped + viewport_h + 1.0);
                }
            }
            // Exact prefix-sum conservation (zero item_spacing drift).
            assert!(
                (top_spacer + remaining_height_sum(&prefix, first_idx) - est_total).abs() < 0.01
            );
            assert!(bottom_spacer >= 0.0);
        }
    }
}

#[test]
fn active_wheel_scroll_not_fought_and_above_viewport_delta_is_additive() {
    use zalo_rust::multi_select::{
        above_viewport_delta, resolve_anchor_scroll_offset, ScrollAnchor,
    };

    // Row strictly above viewport contributes exact (actual - est) additive delta.
    assert_eq!(above_viewport_delta(240.0, 90.0, 850.0, 1000.0), -150.0);
    assert_eq!(above_viewport_delta(50.0, 120.0, 1000.0, 1000.0), 70.0);
    // Rows intersecting or below viewport contribute strictly 0.0 (never fight wheel input).
    assert_eq!(above_viewport_delta(240.0, 90.0, 1050.0, 1000.0), 0.0);
    assert_eq!(above_viewport_delta(50.0, 120.0, 1400.0, 1000.0), 0.0);

    // Maximize -> restore pins reading anchor within <= 1.0 px.
    let ids: Vec<String> = (0..120).map(|i| format!("m{i}")).collect();
    let h_normal: Vec<f32> = (0..120).map(|i| if i % 4 == 0 { 84.0 } else { 46.0 }).collect();
    let h_max: Vec<f32> = (0..120).map(|i| if i % 4 == 0 { 68.0 } else { 38.0 }).collect();
    let anchor = ScrollAnchor::Message {
        msg_id: "m60".into(),
        offset_from_top: 12.0,
    };
    let y_max = resolve_anchor_scroll_offset(&anchor, &ids, &h_max, 960.0).unwrap();
    let expected_max: f32 = h_max[..60].iter().sum::<f32>() - 12.0;
    assert!((y_max - expected_max).abs() <= 1.0);

    let y_restore = resolve_anchor_scroll_offset(&anchor, &ids, &h_normal, 640.0).unwrap();
    let expected_restore: f32 = h_normal[..60].iter().sum::<f32>() - 12.0;
    assert!((y_restore - expected_restore).abs() <= 1.0);
}
