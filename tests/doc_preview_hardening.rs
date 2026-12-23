//! Malformed / hostile input regressions for the in-app document previewer.
//! No network, no real session data; fixtures are generated in memory.

use std::io::{Cursor, Write};
use std::time::Duration;

use zalo_rust::doc_preview::{
    extract_text, preview_document, render_visual_pages, MAX_PREVIEW_BYTES,
};

const ALL_EXTS: &[&str] = &[
    "pdf", "docx", "doc", "xls", "xlsx", "xlsm", "xlsb", "ods", "pptx", "ppt", "odt", "odp",
    "svg", "svgz", "zip", "jar", "epub", "tar", "tgz", "tzst", "gz", "zst", "json", "rtf", "csv",
    "txt",
];

fn zip_bytes(entries: &[(String, Vec<u8>)], method: zip::CompressionMethod) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(method);
    for (name, data) in entries {
        writer.start_file(name.as_str(), options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Minimal single-page PDF with the given MediaBox, with a correct xref table.
fn pdf_with_media_box(w: &str, h: &str) -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] >>"),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn garbage_bytes_never_panic_for_any_extension() {
    let samples: [Vec<u8>; 4] = [
        Vec::new(),
        vec![0xFF; 4096],
        (0..8192u32).map(|i| (i.wrapping_mul(31) % 251) as u8).collect(),
        b"PK\x03\x04\x14\x00\x00\x00garbage".to_vec(),
    ];
    for ext in ALL_EXTS {
        for sample in &samples {
            let _ = extract_text(sample, ext);
            let _ = render_visual_pages(sample, ext, 8);
        }
    }
}

#[test]
fn truncated_zip_containers_are_errors() {
    let full = zip_bytes(
        &[("word/document.xml".into(), b"<document/>".to_vec())],
        zip::CompressionMethod::Stored,
    );
    let cut = &full[..full.len() / 2];
    for ext in ["docx", "pptx", "xlsx", "odt", "zip"] {
        assert!(extract_text(cut, ext).is_err(), "{ext} should reject a truncated zip");
    }
}

#[test]
fn oversized_input_is_rejected_up_front() {
    let big = vec![b'a'; MAX_PREVIEW_BYTES + 1];
    assert!(extract_text(&big, "txt").is_err());
    assert!(render_visual_pages(&big, "pdf", 8).is_empty());
}

#[test]
fn office_zip_with_too_many_entries_is_rejected() {
    let entries: Vec<(String, Vec<u8>)> = (0..10_001)
        .map(|i| (format!("f{i}.xml"), Vec::new()))
        .collect();
    let bytes = zip_bytes(&entries, zip::CompressionMethod::Stored);
    assert!(extract_text(&bytes, "docx").is_err());
}

#[test]
fn deflate_bomb_inside_docx_is_rejected() {
    let entries = [("word/document.xml".to_string(), vec![0u8; 17 * 1024 * 1024])];
    let bytes = zip_bytes(&entries, zip::CompressionMethod::Deflated);
    assert!(bytes.len() < MAX_PREVIEW_BYTES, "fixture must pass the input cap");
    assert!(extract_text(&bytes, "docx").is_err());
}

#[test]
fn zip_listing_stays_bounded_for_many_entries() {
    let entries: Vec<(String, Vec<u8>)> = (0..2_000)
        .map(|i| (format!("f{i}.txt"), Vec::new()))
        .collect();
    let bytes = zip_bytes(&entries, zip::CompressionMethod::Stored);
    let text = extract_text(&bytes, "zip").unwrap();
    assert!(text.lines().count() <= 402);
}

#[test]
fn svg_preview_does_not_read_local_files() {
    let dir = tempfile::tempdir().unwrap();
    let red = dir.path().join("secret.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]))
        .save(&red)
        .unwrap();
    let href = red.to_string_lossy().replace('\\', "/");
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image xlink:href="{href}" width="64" height="64"/></svg>"#
    );
    let pages = render_visual_pages(svg.as_bytes(), "svg", 1);
    assert_eq!(pages.len(), 1, "a valid SVG still renders");
    let img = image::load_from_memory(&pages[0]).unwrap().to_rgba8();
    assert!(
        img.pixels().all(|p| !(p[0] > 200 && p[1] < 60 && p[2] < 60)),
        "local PNG must not be embedded in the rendered preview"
    );
}

#[test]
fn normal_pdf_still_renders() {
    let pdf = pdf_with_media_box("595", "842");
    let pages = render_visual_pages(&pdf, "pdf", 8);
    assert_eq!(pages.len(), 1);
}

#[test]
fn absurd_pdf_page_size_does_not_allocate_giant_pixmap() {
    for (w, h) in [("1000000000", "1000000000"), ("100000", "10"), ("0", "0")] {
        let pdf = pdf_with_media_box(w, h);
        for png in render_visual_pages(&pdf, "pdf", 8) {
            let img = image::load_from_memory(&png).unwrap();
            assert!(img.width() <= 2_400 && img.height() <= 2_400);
        }
    }
}

#[test]
fn guarded_preview_returns_text_and_pages() {
    let out = preview_document(
        br#"{"a":1}"#.to_vec(),
        "json".into(),
        8,
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(out.text.unwrap().contains("\"a\""));
    assert!(out.pages.is_empty());
}
