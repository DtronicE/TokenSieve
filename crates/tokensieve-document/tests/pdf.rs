//! End-to-end PDF tests using a hand-built, spec-compliant minimal PDF generator.

use std::sync::atomic::AtomicBool;
use tokensieve_document::*;

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")
}

/// Build a multi-page PDF (Helvetica, one text line per entry).
fn make_pdf(pages: &[Vec<String>]) -> Vec<u8> {
    let mut objs: Vec<String> = Vec::new();
    let n = pages.len();
    // 1 catalog, 2 pages, 3 font, then (page, content) pairs
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for (i, lines) in pages.iter().enumerate() {
        let content_id = 5 + i * 2;
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"));
        let mut stream = String::new();
        for (k, l) in lines.iter().enumerate() {
            stream.push_str(&format!("BT /F1 11 Tf 72 {} Td ({}) Tj ET\n", 740 - (k as i32) * 16, esc(l)));
        }
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", stream.len(), stream));
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", objs.len() + 1, xref).as_bytes());
    out
}

fn sample(n: usize) -> Vec<u8> {
    let pages: Vec<Vec<String>> = (1..=n)
        .map(|i| {
            let mut lines = vec!["ACME Electrical Installation Standard".to_string(), format!("Chapter {i} overview")];
            if i == 4 {
                lines.push("Grounding conductors must be copper and bonded to the enclosure.".into());
                lines.push("The grounding connection shall be tested annually.".into());
            } else {
                lines.push(format!("General notes for section {i} about lighting and ventilation."));
            }
            lines.push(format!("Page {i} of {n}"));
            lines
        })
        .collect();
    make_pdf(&pages)
}

#[test]
fn extracts_pdf_text_with_page_numbers_and_strips_boilerplate() {
    let bytes = sample(8);
    let doc = load_bytes("standard.pdf", &bytes, &LoadOptions::default(), &AtomicBool::new(false)).expect("pdf should parse");
    assert_eq!(doc.pages.len(), 8);
    assert!(doc.pages[3].text.contains("Grounding conductors"));
    assert!(doc.pages.iter().all(|p| !p.text.contains("ACME Electrical")), "repeated header should be gone: {:?}", doc.pages[0].text);
    assert!(doc.pages.iter().all(|p| !p.text.contains(" of 8")));
    assert!(!doc.removed_boilerplate.is_empty());
    assert!(doc.pages[1].text.contains("Chapter 2"), "distinct chapter lines must be kept");
}

#[test]
fn boilerplate_stripping_can_be_disabled() {
    let doc = load_bytes("s.pdf", &sample(5), &LoadOptions { strip_boilerplate: false, ..Default::default() }, &AtomicBool::new(false)).unwrap();
    assert!(doc.pages[0].text.contains("ACME Electrical"));
}

#[test]
fn question_extraction_over_pdf_finds_the_right_page() {
    let doc = load_bytes("standard.pdf", &sample(10), &LoadOptions::default(), &AtomicBool::new(false)).unwrap();
    let e = extract(&doc, &ExtractOptions { question: "Find the requirements concerning electrical grounding".into(), context_before: 0, context_after: 0, ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
    assert_eq!(e.included_pages, vec![4]);
    assert_eq!(e.omitted_ranges, "1–3, 5–10");
    assert!(e.context_text.contains("PAGE 4 — HIGH RELEVANCE"));
    assert!(e.tokens_context < e.tokens_considered * 2);
}

#[test]
fn page_numbers_in_search_hits() {
    let doc = load_bytes("standard.pdf", &sample(6), &LoadOptions::default(), &AtomicBool::new(false)).unwrap();
    let hits = search(&doc, "grounding", 10);
    assert!(hits.iter().all(|h| h.page == 4));
    assert!(!hits.is_empty());
}
