use super::*;
use anyhow::{Context, bail};
use calamine::{Data, Reader, open_workbook_auto};
use std::{
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
const DOC: &str = "word/document.xml";
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn xml_document(text: &str) -> String {
    let paragraphs = text
        .split('\n')
        .map(|s| {
            format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                xml_escape(s.trim_end_matches('\r'))
            )
        })
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{paragraphs}<w:sectPr/></w:body></w:document>"#
    )
}
fn doc_xml(path: &Path) -> Result<String> {
    let mut z = ZipArchive::new(fs::File::open(path)?)?;
    let mut xml = String::new();
    z.by_name(DOC)?.read_to_string(&mut xml)?;
    Ok(xml)
}
pub fn read_docx(path: &Path, xml: bool) -> Result<String> {
    let source = doc_xml(path)?;
    if xml {
        return Ok(source);
    }
    let x = roxmltree::Document::parse(&source)?;
    Ok(x.descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|p| {
            p.descendants()
                .filter(|n| n.has_tag_name("t"))
                .filter_map(|n| n.text())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
fn rewrite_docx(path: &Path, xml: &str) -> Result<()> {
    roxmltree::Document::parse(xml)?;
    let data = {
        let file = fs::File::open(path)?;
        let mut z = ZipArchive::new(file)?;
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..z.len() {
            let f = z.by_index(i)?;
            if f.name() == DOC {
                out.start_file(DOC, SimpleFileOptions::default())?;
                out.write_all(xml.as_bytes())?;
            } else {
                out.raw_copy_file(f)?;
            }
        }
        out.finish()?.into_inner()
    };
    fs::write(path, data)?;
    Ok(())
}
pub fn write_docx(path: &Path, content: &str, append: bool) -> Result<Value> {
    if append && path.exists() {
        let mut xml = doc_xml(path)?;
        let new = content
            .split('\n')
            .map(|s| {
                format!(
                    "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                    xml_escape(s.trim_end_matches('\r'))
                )
            })
            .collect::<String>();
        let at = xml
            .find("<w:sectPr")
            .or_else(|| xml.rfind("</w:body>"))
            .ok_or_else(|| anyhow!("DOCX body not found"))?;
        xml.insert_str(at, &new);
        rewrite_docx(path, &xml)?;
    } else {
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        let entries=[
            ("[Content_Types].xml",r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
            ("_rels/.rels",r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
            (DOC,xml_document(content)),
        ];
        for (name, data) in entries {
            out.start_file(name, SimpleFileOptions::default())?;
            out.write_all(data.as_bytes())?;
        }
        fs::write(path, out.finish()?.into_inner())?;
    }
    Ok(json!({"path":path,"format":"docx"}))
}
pub fn edit_docx(path: &Path, old: &str, new: &str, count: usize) -> Result<Value> {
    let data = doc_xml(path)?;
    let found = data.matches(old).count();
    if found != count {
        bail!("Expected {count} XML matches, found {found}")
    }
    rewrite_docx(path, &data.replace(old, new))?;
    Ok(json!({"path":path,"replacements":found,"format":"docx"}))
}
fn cell(s: &str) -> Result<(u32, u32)> {
    let s = s.trim().trim_start_matches('$').replace('$', "");
    let split = s
        .find(|c: char| c.is_ascii_digit())
        .ok_or_else(|| anyhow!("Invalid cell reference"))?;
    let (col, row) = s.split_at(split);
    let mut c = 0u32;
    for x in col.bytes() {
        if !x.is_ascii_alphabetic() {
            bail!("Invalid column")
        };
        c = c
            .checked_mul(26)
            .and_then(|v| v.checked_add((x.to_ascii_uppercase() - b'A' + 1) as u32))
            .ok_or_else(|| anyhow!("Column out of range"))?
    }
    let r = row.parse::<u32>()?;
    if r == 0 || c == 0 || r > 1_048_576 || c > 16_384 {
        bail!("Cell out of range")
    }
    Ok((r - 1, c - 1))
}
fn cell_value(v: &Data) -> Value {
    match v {
        Data::Empty => Value::Null,
        Data::Int(n) => json!(n),
        Data::Float(n) => json!(n),
        Data::Bool(b) => json!(b),
        x => json!(x.to_string()),
    }
}
pub fn read_sheet(path: &Path, sheet: &str, range: &str, start: u32, limit: u32) -> Result<Value> {
    let mut book = open_workbook_auto(path)?;
    let names = book.sheet_names().to_vec();
    let name = if sheet.is_empty() {
        names.first().cloned()
    } else if let Ok(n) = sheet.parse::<usize>() {
        names.get(n).cloned()
    } else {
        Some(sheet.to_owned())
    }
    .ok_or_else(|| anyhow!("Sheet not found"))?;
    let data = book.worksheet_range(&name)?;
    let (first, last) = if range.is_empty() {
        let begin = data.start().unwrap_or((0, 0));
        let end = data.end().unwrap_or(begin);
        (
            (begin.0.saturating_add(start - 1), begin.1),
            (
                end.0
                    .min(begin.0.saturating_add(start - 1).saturating_add(limit - 1)),
                end.1,
            ),
        )
    } else {
        let (a, b) = range.split_once(':').unwrap_or((range, range));
        (cell(a)?, cell(b)?)
    };
    if last.0 < first.0 || last.1 < first.1 {
        return Ok(json!({"path":path,"sheet":name,"sheets":names,"rows":[]}));
    }
    let count = (last.0 - first.0 + 1) as u64 * (last.1 - first.1 + 1) as u64;
    if count > 100_000 {
        bail!("Select a smaller cell range (100000 cells max)")
    }
    let rows = (first.0..=last.0)
        .map(|r| {
            (first.1..=last.1)
                .map(|c| {
                    data.get_value((r, c))
                        .map(cell_value)
                        .unwrap_or(Value::Null)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"path":path,"sheet":name,"sheets":names,"start_row":first.0+1,"start_column":first.1+1,"rows":rows}),
    )
}
pub fn write_sheet(path: &Path, content: &str, sheet: &str, append: bool) -> Result<Value> {
    if append && path.exists() {
        bail!(
            "Spreadsheet append would replace workbook formatting; use explicit shell/library editing instead"
        )
    }
    let values: Value =
        serde_json::from_str(content).context("Excel content must be a JSON 2D array")?;
    let rows = values
        .as_array()
        .ok_or_else(|| anyhow!("Excel content must be a JSON 2D array"))?;
    let mut book = rust_xlsxwriter::Workbook::new();
    let ws = book.add_worksheet();
    if !sheet.is_empty() {
        ws.set_name(sheet)?;
    }
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row
            .as_array()
            .ok_or_else(|| anyhow!("Rows must be arrays"))?
            .iter()
            .enumerate()
        {
            let r = u32::try_from(r)?;
            let c = u16::try_from(c)?;
            match value {
                Value::Null => {}
                Value::Bool(b) => {
                    ws.write_boolean(r, c, *b)?;
                }
                Value::Number(n) => {
                    ws.write_number(
                        r,
                        c,
                        n.as_f64().ok_or_else(|| anyhow!("Invalid numeric cell"))?,
                    )?;
                }
                Value::String(s) => {
                    ws.write_string(r, c, s)?;
                }
                _ => {
                    bail!("Cells must be scalar values")
                }
            }
        }
    }
    book.save(path)?;
    Ok(json!({"path":path,"rows":rows.len(),"format":"xlsx"}))
}
pub fn image_mime(p: &Path) -> Option<&'static str> {
    match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}
pub fn image_value(path: &str, bytes: &[u8], mime: &str) -> Value {
    json!({"path":path,"mimeType":mime,"bytes":bytes.len(),"_image":base64::engine::general_purpose::STANDARD.encode(bytes)})
}
pub fn mcp_content(v: &Value) -> (Vec<Value>, Value) {
    let mut content = Vec::new();
    fn extract(v: &Value, c: &mut Vec<Value>) -> Value {
        if let Some(data) = v.get("_image").and_then(Value::as_str) {
            c.push(json!({"type":"image","data":data,"mimeType":v["mimeType"]}));
            let mut meta = v.clone();
            meta.as_object_mut().unwrap().remove("_image");
            meta
        } else if let Some(xs) = v.as_array() {
            json!(xs.iter().map(|x| extract(x, c)).collect::<Vec<_>>())
        } else {
            v.clone()
        }
    }
    let meta = extract(v, &mut content);
    let text = meta
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| serde_json::to_string_pretty(&meta).unwrap_or_default());
    content.insert(0, json!({"type":"text","text":text}));
    (content, meta)
}
