use crate::transcription::Segment;
use anyhow::{bail, Result};
use docx_rs::{Docx, Paragraph, Run};
use printpdf::*;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

pub fn export_content(
    format: &str,
    title: &str,
    content: &str,
    segments: &[Segment],
    dest: &Path,
) -> Result<()> {
    match format.to_lowercase().as_str() {
        "txt" | "md" => {
            fs::write(dest, content)?;
        }
        "json" => {
            let payload = serde_json::json!({
                "title": title,
                "content": content,
                "segments": segments
            });
            fs::write(dest, serde_json::to_string_pretty(&payload)?)?;
        }
        "srt" => {
            let mut out = String::new();
            for (i, seg) in segments.iter().enumerate() {
                out.push_str(&format!("{}\n{} --> {}\n{}\n\n", i + 1, seg.start, seg.end, seg.text));
            }
            fs::write(dest, out)?;
        }
        "vtt" => {
            let mut out = String::from("WEBVTT\n\n");
            for seg in segments {
                let start = seg.start.replace(',', ".");
                let end = seg.end.replace(',', ".");
                out.push_str(&format!("{} --> {}\n{}\n\n", start, end, seg.text));
            }
            fs::write(dest, out)?;
        }
        "docx" => {
            let file = File::create(dest)?;
            let mut doc = Docx::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(title).bold()));
            for line in content.lines() {
                doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_text(line)));
            }
            doc.build().pack(file)?;
        }
        "pdf" => {
            let (doc, page1, layer1) = PdfDocument::new(title, Mm(210.0), Mm(297.0), "Layer 1");
            let layer = doc.get_page(page1).get_layer(layer1);
            let font = doc.add_builtin_font(BuiltinFont::Helvetica)?;
            let mut y = 275.0;
            for line in content.lines() {
                if y < 20.0 {
                    break;
                }
                layer.use_text(line, 10.0, Mm(18.0), Mm(y), &font);
                y -= 6.0;
            }
            doc.save(&mut BufWriter::new(File::create(dest)?))?;
        }
        other => bail!("Formato de exportação não suportado: {}", other),
    }
    Ok(())
}
