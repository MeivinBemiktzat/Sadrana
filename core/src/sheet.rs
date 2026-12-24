//! כתיבת גיליון Excel אמיתי (XLSX) מטבלאות.
use crate::util::*;
use serde_json::Value;
use std::io::Write;

fn x(s: &str) -> String {
    esc_html(&s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>())
}
fn col(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

pub fn xlsx(out: &[Value]) -> R<Vec<u8>> {
    let mut tabs: Vec<&Value> = out.iter().filter(|o| o["type"] == "table").collect();
    tabs.truncate(30);
    if tabs.is_empty() {
        return Err("אין טבלה לשמירה".into());
    }
    let (mut names, mut used) = (vec![], std::collections::HashSet::new());
    for (i, t) in tabs.iter().enumerate() {
        let b: String = t["title"].as_str().unwrap_or("").chars().filter(|c| !"[]:*?/\\'".contains(*c)).take(26).collect();
        let b = if b.trim().is_empty() { format!("גיליון {}", i + 1) } else { b.trim().to_string() };
        let mut n = b.clone();
        let mut k = 2;
        while !used.insert(n.to_lowercase()) {
            n = format!("{b} {k}");
            k += 1;
        }
        names.push(n);
    }
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let mut put = |n: &str, s: String| -> R<()> {
        z.start_file(n, zip::write::SimpleFileOptions::default()).es()?;
        z.write_all(format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{s}").as_bytes()).es()
    };
    let m = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let each = |f: &dyn Fn(usize) -> String| (1..=tabs.len()).map(f).collect::<String>();
    put("[Content_Types].xml", format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>{}</Types>", each(&|i| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"))))?;
    put("_rels/.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{r}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"))?;
    put("xl/_rels/workbook.xml.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}<Relationship Id=\"rId99\" Type=\"{r}/styles\" Target=\"styles.xml\"/></Relationships>", each(&|i| format!("<Relationship Id=\"rId{i}\" Type=\"{r}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"))))?;
    put("xl/workbook.xml", format!("<workbook xmlns=\"{m}\" xmlns:r=\"{r}\"><sheets>{}</sheets></workbook>", each(&|i| format!("<sheet name=\"{}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>", x(&names[i - 1])))))?;
    put("xl/styles.xml", format!("<styleSheet xmlns=\"{m}\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Arial\"/></font><font><b/><sz val=\"11\"/><name val=\"Arial\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFDDEFEC\"/></patternFill></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf xfId=\"0\"/><xf fontId=\"1\" fillId=\"2\" applyFont=\"1\" applyFill=\"1\" xfId=\"0\"/></cellXfs></styleSheet>"))?;
    for (i, t) in tabs.iter().enumerate() {
        let head = t["columns"].as_array().cloned().unwrap_or_default();
        let rows = t["rows"].as_array().cloned().unwrap_or_default();
        let mut w: Vec<usize> = vec![8; head.len()];
        let mut b = String::new();
        for (n, row) in std::iter::once(&Value::Array(head.clone())).chain(rows.iter()).take(1_048_000).enumerate() {
            b.push_str(&format!("<row r=\"{}\">", n + 1));
            for (c, v) in row.as_array().into_iter().flatten().enumerate() {
                let (at, st) = (format!("{}{}", col(c), n + 1), if n == 0 { " s=\"1\"" } else { "" });
                if let (Some(f), true) = (v.as_f64(), n > 0) {
                    b.push_str(&format!("<c r=\"{at}\"><v>{f}</v></c>"));
                } else {
                    let s = cut(&crate::reports::cell(v), 32_000);
                    if let Some(x) = w.get_mut(c) {
                        *x = (*x).max(s.chars().count().min(60) + 2);
                    }
                    b.push_str(&format!("<c r=\"{at}\"{st} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", x(&s)));
                }
            }
            b.push_str("</row>");
        }
        let cols: String = w.iter().enumerate().map(|(i, w)| format!("<col min=\"{0}\" max=\"{0}\" width=\"{w}\" customWidth=\"1\"/>", i + 1)).collect();
        let filter = if head.is_empty() { String::new() } else { format!("<autoFilter ref=\"A1:{}{}\"/>", col(head.len() - 1), rows.len() + 1) };
        put(&format!("xl/worksheets/sheet{}.xml", i + 1), format!("<worksheet xmlns=\"{m}\"><sheetViews><sheetView rightToLeft=\"1\" workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>{}<sheetData>{b}</sheetData>{filter}</worksheet>", if cols.is_empty() { cols } else { format!("<cols>{cols}</cols>") }))?;
    }
    Ok(z.finish().es()?.into_inner())
}
