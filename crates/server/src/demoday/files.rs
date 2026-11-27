//! Presentation files: upload (PDF; PPTX only when LibreOffice is installed),
//! magic-byte checks, page count, PPTX -> PDF conversion and serving.

use super::repo::{self, now_ms, EventRow, FileRow, TeamRow};
use super::{ApiErr, ApiResult};
use app::ssr::AppState;
use axum::body::Body;
use axum::extract::Multipart;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use std::path::Path;

pub const MAX_UPLOAD_MB: u64 = 50;

/// Rough page count of a PDF (`/Type /Page` objects); the viewer clamps anyway.
pub fn pdf_pages(bytes: &[u8]) -> Option<i32> {
    let mut n = 0;
    let pat = b"/Type";
    let mut i = 0;
    while i + pat.len() < bytes.len() {
        if &bytes[i..i + pat.len()] == pat {
            let mut j = i + pat.len();
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\n' || bytes[j] == b'\r') {
                j += 1;
            }
            if bytes[j..].starts_with(b"/Page") && !bytes[j..].starts_with(b"/Pages") {
                n += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    (n > 0).then_some(n)
}

fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\' && *c != '"')
        .take(120)
        .collect()
}

/// Reads the `file` field, checks it and stores it as the team's active presentation.
pub async fn save_presentation(
    st: &AppState,
    ev: &EventRow,
    team: &TeamRow,
    mut mp: Multipart,
    by: &str,
) -> ApiResult<FileRow> {
    let soffice = super::admin::soffice();
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name() != Some("file") {
            continue;
        }
        let name = clean_name(field.file_name().unwrap_or("file"));
        let ext = name
            .rsplit('.')
            .next()
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let bytes = field
            .bytes()
            .await
            .map_err(|_| ApiErr::new(StatusCode::PAYLOAD_TOO_LARGE, "dd.err.file_size"))?;
        if bytes.is_empty() {
            return Err(ApiErr::bad("dd.err.file_required"));
        }
        if bytes.len() as u64 > MAX_UPLOAD_MB * 1024 * 1024 {
            return Err(ApiErr::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "dd.err.file_size",
            ));
        }
        let ok_type = match ext.as_str() {
            "pdf" => bytes.starts_with(b"%PDF-"),
            "pptx" => soffice.is_some() && bytes.starts_with(b"PK\x03\x04"),
            _ => false,
        };
        if !ok_type {
            return Err(ApiErr::bad(if soffice.is_some() {
                "dd.err.file_type_pptx"
            } else {
                "dd.err.file_type"
            }));
        }
        let rel = repo::upload_rel(ev.org_id, &ext);
        let full = st.data_dir.join(&rel);
        if let Some(dir) = full.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|_| ApiErr::new(StatusCode::INTERNAL_SERVER_ERROR, "err.internal"))?;
        }
        tokio::fs::write(&full, &bytes)
            .await
            .map_err(|_| ApiErr::new(StatusCode::INTERNAL_SERVER_ERROR, "err.internal"))?;
        let (pdf_path, pages, conv) = if ext == "pdf" {
            (None, pdf_pages(&bytes), None)
        } else {
            match convert_pptx(soffice.as_deref().unwrap_or("soffice"), &full).await {
                Some(pdf) => {
                    let pb = tokio::fs::read(&pdf).await.unwrap_or_default();
                    let prel = rel.trim_end_matches(".pptx").to_string() + ".pdf";
                    let _ = tokio::fs::rename(&pdf, st.data_dir.join(&prel)).await;
                    (Some(prel), pdf_pages(&pb), Some("done".to_string()))
                }
                None => (None, None, Some("failed".to_string())),
            }
        };
        let mut tx = st.pool.begin().await?;
        sqlx::query(
            "update dd_team_files set active = false where team_id = $1 and kind = 'presentation'",
        )
        .bind(team.id)
        .execute(&mut *tx)
        .await?;
        let f: FileRow = sqlx::query_as(
            "insert into dd_team_files (org_id, event_id, team_id, kind, path, pdf_path, orig_name, ext, size, pages, conv, uploaded_by, created_at)
             values ($1, $2, $3, 'presentation', $4, $5, $6, $7, $8, $9, $10, $11, $12)
             returning id, team_id, path, pdf_path, orig_name, ext, size, pages, conv, missing, created_at",
        )
        .bind(ev.org_id)
        .bind(ev.id)
        .bind(team.id)
        .bind(&rel)
        .bind(pdf_path)
        .bind(&name)
        .bind(&ext)
        .bind(bytes.len() as i64)
        .bind(pages)
        .bind(conv)
        .bind(by)
        .bind(now_ms())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(f);
    }
    Err(ApiErr::bad("dd.err.file_required"))
}

/// PPTX -> PDF with LibreOffice (one at a time, 90 s limit). None on failure.
async fn convert_pptx(soffice: &str, file: &Path) -> Option<std::path::PathBuf> {
    static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _g = LOCK.lock().await;
    let dir = file.parent()?;
    let run = tokio::process::Command::new(soffice)
        .arg("--headless")
        .arg("--convert-to")
        .arg("pdf")
        .arg("--outdir")
        .arg(dir)
        .arg(file)
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(90), run)
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let pdf = file.with_extension("pdf");
    pdf.exists().then_some(pdf)
}

/// Streams the viewable PDF of a file record (inline, for pdf.js).
pub async fn serve(st: &AppState, f: &FileRow) -> ApiResult<Response> {
    let rel = f.viewable().ok_or_else(ApiErr::not_found)?;
    if rel.contains("..") {
        return Err(ApiErr::not_found());
    }
    let bytes = tokio::fs::read(st.data_dir.join(rel))
        .await
        .map_err(|_| ApiErr::not_found())?;
    let mut res = Response::new(Body::from(bytes));
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    let disp = format!(
        "inline; filename=\"{}\"",
        f.orig_name
            .replace(|c: char| !c.is_ascii() || c == '"', "_")
    );
    if let Ok(v) = HeaderValue::from_str(&disp) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts_pages() {
        let pdf = b"%PDF-1.4\n1 0 obj << /Type /Pages /Kids [2 0 R 3 0 R] >>\n2 0 obj << /Type /Page >>\n3 0 obj <</Type/Page>>";
        assert_eq!(super::pdf_pages(pdf), Some(2));
        assert_eq!(super::pdf_pages(b"nothing"), None);
        assert_eq!(super::clean_name("a/b\"c.pdf"), "abc.pdf");
    }
}
