//! Pure helpers for Zalo-style multi-select message workflows and virtualized chat scrolling.

use std::collections::HashSet;

use crate::chat::ChatMessage;

/// Pointer movement threshold (logical px) before a press-drag enters multi-select.
pub const DRAG_SELECT_THRESHOLD_PX: f32 = 6.0;
/// Right-edge scrollbar track guard (logical px) excluded from drag-select initiation.
pub const SCROLLBAR_GUARD_PX: f32 = 16.0;
/// Top/bottom hot-zone height (logical px) that triggers gentle auto-scroll during drag-select.
pub const EDGE_AUTO_SCROLL_PX: f32 = 28.0;
/// Maximum edge auto-scroll speed (logical px/sec) during active drag-select.
pub const MAX_AUTO_SCROLL_SPEED_PX_PER_SEC: f32 = 480.0;
/// Overscan margin (logical px) rendered above and below the active chat viewport.
pub const VIRTUAL_OVERSCAN_PX: f32 = 600.0;

/// Per-thread reading anchor used to keep the visible message locked across
/// window maximize/restore, resize, inspector toggle, and above-anchor height updates.
#[derive(Debug, Clone, PartialEq)]
pub enum ScrollAnchor {
    Bottom,
    Message {
        msg_id: String,
        offset_from_top: f32,
    },
}

/// Resolve the exact compensated `vertical_scroll_offset` that keeps `anchor` visually
/// pinned in place after width/height changes or row height re-measurements.
pub fn resolve_anchor_scroll_offset(
    anchor: &ScrollAnchor,
    ordered_ids: &[String],
    heights: &[f32],
    viewport_h: f32,
) -> Option<f32> {
    if heights.is_empty() || ordered_ids.len() != heights.len() {
        return None;
    }
    let total_h: f32 = heights.iter().map(|h| h.max(0.0)).sum();
    let max_scroll = (total_h - viewport_h.max(1.0)).max(0.0);
    match anchor {
        ScrollAnchor::Bottom => Some(max_scroll),
        ScrollAnchor::Message {
            msg_id,
            offset_from_top,
        } => {
            let idx = ordered_ids.iter().position(|id| id == msg_id)?;
            let anchor_y: f32 = heights[..idx].iter().map(|h| h.max(0.0)).sum();
            Some((anchor_y - *offset_from_top).clamp(0.0, max_scroll))
        }
    }
}

/// Index-anchored contiguous range selection (immune to scroll jumps or pixel drift).
/// Re-resolves both `origin_msg_id` and `current_msg_id` inside `ordered_ids`.
pub fn index_range_select(
    base_selection: &HashSet<String>,
    ordered_ids: &[String],
    origin_msg_id: &str,
    current_msg_id: &str,
) -> HashSet<String> {
    let mut out = base_selection.clone();
    let Some(o_idx) = ordered_ids.iter().position(|id| id == origin_msg_id) else {
        return out;
    };
    let Some(c_idx) = ordered_ids.iter().position(|id| id == current_msg_id) else {
        return out;
    };
    let (lo, hi) = if o_idx <= c_idx {
        (o_idx, c_idx)
    } else {
        (c_idx, o_idx)
    };
    for id in &ordered_ids[lo..=hi] {
        if !id.is_empty() {
            out.insert(id.clone());
        }
    }
    out
}

/// Compute a smooth, `dt`-clamped auto-scroll delta (px/frame) when the active drag-select
/// pointer is strictly inside the top/bottom [`EDGE_AUTO_SCROLL_PX`] edge hot zones.
/// Returns strictly `0.0` everywhere inside the middle of the chat viewport.
pub fn compute_auto_scroll_delta_dt(
    ptr_y: f32,
    viewport_top: f32,
    viewport_bottom: f32,
    dt_secs: f32,
) -> f32 {
    let dt = dt_secs.clamp(0.0, 0.05);
    if dt <= 0.0 {
        return 0.0;
    }
    let max_step = MAX_AUTO_SCROLL_SPEED_PX_PER_SEC * dt;
    if ptr_y < viewport_top + EDGE_AUTO_SCROLL_PX {
        let ratio = ((viewport_top + EDGE_AUTO_SCROLL_PX - ptr_y) / EDGE_AUTO_SCROLL_PX).clamp(0.0, 1.0);
        -(max_step * (0.35 + 0.65 * ratio)).min(max_step)
    } else if ptr_y > viewport_bottom - EDGE_AUTO_SCROLL_PX {
        let ratio = ((ptr_y - (viewport_bottom - EDGE_AUTO_SCROLL_PX)) / EDGE_AUTO_SCROLL_PX).clamp(0.0, 1.0);
        (max_step * (0.35 + 0.65 * ratio)).min(max_step)
    } else {
        0.0
    }
}

/// Return `true` when `ptr_x` is inside the right-hand scrollbar track/thumb guard strip.
#[inline]
pub fn is_in_scrollbar_guard(ptr_x: f32, viewport_right: f32) -> bool {
    ptr_x >= viewport_right - SCROLLBAR_GUARD_PX
}

/// Decide whether a pointer drag should enter/promote to multi-select mode.
///
/// - When started on empty gutter/background (`started_on_bubble_bounds == None`), promote once
///   movement exceeds [`DRAG_SELECT_THRESHOLD_PX`].
/// - When started inside a text bubble, keep normal intra-bubble text selection while `cur_y`
///   stays within that bubble's vertical bounds; promote once the pointer drags vertically out.
pub fn should_promote_drag_to_multiselect(
    origin_x: f32,
    origin_y: f32,
    cur_x: f32,
    cur_y: f32,
    started_on_bubble_bounds: Option<(f32, f32)>,
) -> bool {
    let dx = cur_x - origin_x;
    let dy = cur_y - origin_y;
    if (dx * dx + dy * dy).sqrt() < DRAG_SELECT_THRESHOLD_PX {
        return false;
    }
    match started_on_bubble_bounds {
        None => true,
        Some((top, bot)) => {
            let (lo, hi) = if top <= bot { (top, bot) } else { (bot, top) };
            cur_y < lo || cur_y > hi
        }
    }
}

/// Compute a gentle auto-scroll delta (px/frame) when the active drag-select pointer is held
/// within [`EDGE_AUTO_SCROLL_PX`] of the chat viewport top or bottom edge.
pub fn compute_auto_scroll_delta(ptr_y: f32, viewport_top: f32, viewport_bottom: f32) -> f32 {
    if ptr_y < viewport_top + EDGE_AUTO_SCROLL_PX {
        let ratio = ((viewport_top + EDGE_AUTO_SCROLL_PX - ptr_y) / EDGE_AUTO_SCROLL_PX).clamp(0.0, 1.0);
        -(4.0 + ratio * 10.0)
    } else if ptr_y > viewport_bottom - EDGE_AUTO_SCROLL_PX {
        let ratio = ((ptr_y - (viewport_bottom - EDGE_AUTO_SCROLL_PX)) / EDGE_AUTO_SCROLL_PX).clamp(0.0, 1.0);
        4.0 + ratio * 10.0
    } else {
        0.0
    }
}

/// Recompute selection reversibly from `base_selection` plus every row whose vertical band
/// `[row_top_content_y, row_bot_content_y]` overlaps `[origin_content_y, current_content_y]`.
pub fn apply_reversible_sweep(
    base_selection: &HashSet<String>,
    rows_content_y: &[(String, f32, f32)],
    origin_content_y: f32,
    current_content_y: f32,
) -> HashSet<String> {
    let mut out = base_selection.clone();
    for (mid, r_top, r_bot) in rows_content_y {
        if intervals_overlap(origin_content_y, current_content_y, *r_top, *r_bot) {
            out.insert(mid.clone());
        }
    }
    out
}

/// Return `true` when releasing a drag-select with zero selected messages should exit multi-select.
#[inline]
pub fn should_exit_empty_multiselect(selected_count: usize) -> bool {
    selected_count == 0
}

/// Return the contiguous slice of IDs between `anchor_id` and `target_id` (inclusive)
/// within `ordered_ids`. Falls back to `[target_id]` when the anchor is missing.
pub fn range_select_ids(ordered_ids: &[String], anchor_id: &str, target_id: &str) -> Vec<String> {
    let Some(t_idx) = ordered_ids.iter().position(|id| id == target_id) else {
        return Vec::new();
    };
    let Some(a_idx) = ordered_ids.iter().position(|id| id == anchor_id) else {
        return vec![target_id.to_string()];
    };
    let (lo, hi) = if a_idx <= t_idx {
        (a_idx, t_idx)
    } else {
        (t_idx, a_idx)
    };
    ordered_ids[lo..=hi].to_vec()
}

/// Return `true` when two vertical intervals `[a_top, a_bot]` and `[b_top, b_bot]` overlap.
#[inline]
pub fn intervals_overlap(a_top: f32, a_bot: f32, b_top: f32, b_bot: f32) -> bool {
    let (a0, a1) = if a_top <= a_bot {
        (a_top, a_bot)
    } else {
        (a_bot, a_top)
    };
    let (b0, b1) = if b_top <= b_bot {
        (b_top, b_bot)
    } else {
        (b_bot, b_top)
    };
    a0 <= b1 && b0 <= a1
}

/// Format selected messages in chronological order for clipboard copy.
/// A single message copies its plain text; multiple messages include `[HH:MM] Sender:` prefixes.
pub fn format_selected_messages_for_copy(messages: &[&ChatMessage]) -> String {
    if messages.is_empty() {
        return String::new();
    }
    let mut sorted: Vec<&ChatMessage> = messages.to_vec();
    sorted.sort_by_key(|m| m.ts);
    if sorted.len() == 1 {
        return sorted[0].text.clone();
    }
    let mut out = String::new();
    for (idx, m) in sorted.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let sender = if m.is_outgoing {
            "Tôi"
        } else if m.sender.trim().is_empty() {
            "Thành viên"
        } else {
            m.sender.trim()
        };
        if m.time.trim().is_empty() {
            out.push_str(sender);
        } else {
            out.push('[');
            out.push_str(m.time.trim());
            out.push_str("] ");
            out.push_str(sender);
        }
        out.push_str(": ");
        out.push_str(m.text.trim());
    }
    out
}

/// Result of culling a vertical message stream to the visible scroll viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualWindow {
    pub first_idx: usize,
    pub last_idx_excl: usize,
    pub top_spacer_h: f32,
    pub bottom_spacer_h: f32,
}

/// Compute which rows intersect `[scroll_y - overscan_px, scroll_y + viewport_h + overscan_px]`
/// along with exact top/bottom spacer heights so scrollbar geometry stays stable.
pub fn compute_virtual_window(
    heights: &[f32],
    scroll_y: f32,
    viewport_h: f32,
    overscan_px: f32,
) -> VirtualWindow {
    let n = heights.len();
    if n == 0 {
        return VirtualWindow {
            first_idx: 0,
            last_idx_excl: 0,
            top_spacer_h: 0.0,
            bottom_spacer_h: 0.0,
        };
    }
    let min_y = (scroll_y - overscan_px.max(0.0)).max(0.0);
    let max_y = (scroll_y + viewport_h.max(1.0) + overscan_px.max(0.0)).max(min_y);

    let mut y = 0.0_f32;
    let mut first_idx = n;
    let mut last_idx_excl = 0usize;
    let mut top_spacer_h = 0.0_f32;

    for (i, &raw_h) in heights.iter().enumerate() {
        let h = raw_h.max(0.0);
        let row_top = y;
        let row_bot = y + h;
        if row_bot >= min_y && row_top <= max_y {
            if first_idx == n {
                first_idx = i;
                top_spacer_h = row_top;
            }
            last_idx_excl = i + 1;
        }
        y = row_bot;
    }
    let total_h = y;

    if first_idx == n {
        // Scroll offset is past the end (or before everything): keep the tail row mounted.
        let tail = n - 1;
        let tail_h = heights[tail].max(0.0);
        return VirtualWindow {
            first_idx: tail,
            last_idx_excl: n,
            top_spacer_h: (total_h - tail_h).max(0.0),
            bottom_spacer_h: 0.0,
        };
    }

    let mut rendered_end_y = top_spacer_h;
    for &raw_h in &heights[first_idx..last_idx_excl] {
        rendered_end_y += raw_h.max(0.0);
    }
    let bottom_spacer_h = (total_h - rendered_end_y).max(0.0);

    VirtualWindow {
        first_idx,
        last_idx_excl,
        top_spacer_h,
        bottom_spacer_h,
    }
}

/// Fast conservative height estimate for an unmeasured chat message row.
pub fn estimate_message_row_height(msg: &ChatMessage, wrap_width: f32) -> f32 {
    if msg.kind == crate::message_model::MessageKind::System {
        return 34.0;
    }
    if msg.sticker_id.is_some() {
        return 148.0;
    }
    if msg.photo_original_url.is_some()
        || msg.link_thumb.is_some()
        || msg.kind == crate::message_model::MessageKind::Photo
        || msg.kind == crate::message_model::MessageKind::Video
    {
        return 240.0;
    }
    if msg.oa_card.is_some() {
        return 190.0;
    }
    let chars_per_line = ((wrap_width.max(120.0)) / 7.8).max(16.0) as usize;
    let lines = msg
        .text
        .split('\n')
        .map(|seg| seg.chars().count().div_ceil(chars_per_line).max(1))
        .sum::<usize>()
        .max(1);
    let base = 42.0 + (lines.saturating_sub(1) as f32) * 20.5;
    let reply_extra = if msg.reply_to_id.is_some() { 38.0 } else { 0.0 };
    let react_extra = if !msg.reaction_summaries.is_empty() { 22.0 } else { 0.0 };
    base + reply_extra + react_extra
}

/// Build cumulative prefix sums of length `heights.len() + 1` where
/// `prefix[i]` is the estimated starting Y coordinate of row `i`.
pub fn build_prefix_sums(heights: &[f32]) -> Vec<f32> {
    let mut prefix = Vec::with_capacity(heights.len() + 1);
    let mut acc = 0.0_f32;
    prefix.push(0.0);
    for &raw_h in heights {
        acc += raw_h.max(0.0);
        prefix.push(acc);
    }
    prefix
}

/// Binary-search the first row index whose bottom edge is strictly greater than `target_y`.
/// Returns `0` for empty slices and clamps to `n - 1` when `target_y` is past the end.
pub fn find_first_visible_idx(prefix_sums: &[f32], target_y: f32) -> usize {
    if prefix_sums.len() <= 1 {
        return 0;
    }
    let n = prefix_sums.len() - 1;
    let y = target_y.max(0.0);
    let mut lo = 0usize;
    let mut hi = n;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if prefix_sums[mid + 1] <= y {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo.min(n - 1)
}

/// Return the remaining estimated height sum from `start_idx` to the end of the list.
#[inline]
pub fn remaining_height_sum(prefix_sums: &[f32], start_idx: usize) -> f32 {
    let Some(&total) = prefix_sums.last() else {
        return 0.0;
    };
    let idx = start_idx.min(prefix_sums.len().saturating_sub(1));
    (total - prefix_sums[idx]).max(0.0)
}

/// Return `true` only once the **real** rendered cursor Y has passed `viewport_max_y + overscan_px`.
#[inline]
pub fn should_stop_virtual_render(
    actual_content_y: f32,
    viewport_max_y: f32,
    overscan_px: f32,
) -> bool {
    actual_content_y >= viewport_max_y + overscan_px.max(0.0)
}

/// Zero-blank-void guard: when the final row has been rendered and the actual content bottom
/// falls short of the viewport bottom, return the clamped scroll offset that fills the viewport.
#[inline]
pub fn clamp_no_blank_void(
    actual_total_content_y: f32,
    viewport_min_y: f32,
    viewport_h: f32,
) -> Option<f32> {
    let vh = viewport_h.max(1.0);
    if actual_total_content_y < viewport_min_y + vh - 1.0 {
        Some((actual_total_content_y - vh).max(0.0))
    } else {
        None
    }
}

/// Additive scroll-offset adjustment for a measured row strictly above `viewport_min_y`.
/// Returns `0.0` for any row intersecting or below the visible viewport so active wheel
/// scrolling is never fought.
#[inline]
pub fn above_viewport_delta(
    est_h: f32,
    actual_h: f32,
    row_end_content_y: f32,
    viewport_min_y: f32,
) -> f32 {
    if row_end_content_y <= viewport_min_y {
        actual_h.max(0.0) - est_h.max(0.0)
    } else {
        0.0
    }
}
