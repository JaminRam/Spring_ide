//! Small lexical highlighter for the first editor. No language server at startup.
use eframe::egui::{text::LayoutJob, Color32 as Color, FontId, TextFormat};

const KEYWORDS:&str="as async await break class continue def elif else except finally for from if import in is lambda not pass raise return try while with yield false none true fn let pub use mod struct impl enum match mut const void int double float bool char long unsigned include define select insert update delete create drop alter table values into where order by asc desc join left right group having limit offset on primary key or and null begin commit rollback replace exists real integer text";

pub fn layout(source: &str, extension: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut rest = source;
    let font_id = FontId::monospace(size);
    let normal = Color::from_rgb(213, 220, 227);
    let sql = extension == "sql";
    let hash = matches!(extension, "py" | "toml" | "ini");
    while !rest.is_empty() {
        let first = rest.chars().next().unwrap();
        let (len, color) = if (sql && rest.starts_with("--"))
            || (hash && first == '#')
            || (!sql && !hash && rest.starts_with("//"))
        {
            (
                rest.find('\n').unwrap_or(rest.len()),
                Color::from_rgb(132, 152, 161),
            )
        } else if matches!(first, '\'' | '"' | '`') {
            let mut end = 1;
            let mut escaped = false;
            for c in rest[1..].chars() {
                if c == '\n' {
                    break;
                }
                end += c.len_utf8();
                if !escaped && c == first {
                    break;
                }
                escaped = !escaped && c == '\\';
            }
            (end, Color::from_rgb(163, 218, 156))
        } else if first.is_alphanumeric() || first == '_' {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let word = &rest[..end];
            let color = if first.is_ascii_digit() {
                Color::from_rgb(244, 191, 121)
            } else if KEYWORDS
                .split_ascii_whitespace()
                .any(|w| word.eq_ignore_ascii_case(w))
            {
                Color::from_rgb(199, 168, 255)
            } else if rest[end..].starts_with('(') {
                Color::from_rgb(130, 186, 255)
            } else {
                normal
            };
            (end, color)
        } else {
            (first.len_utf8(), normal)
        };
        if let Some(last) = job.sections.last_mut().filter(|s| s.format.color == color) {
            last.byte_range.end += len;
            job.text.push_str(&rest[..len]);
        } else {
            job.append(
                &rest[..len],
                0.,
                TextFormat {
                    font_id: font_id.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
        rest = &rest[len..];
    }
    job
}

#[test]
fn highlighter_preserves_unicode_and_incomplete_strings() {
    for text in [
        "λ = 'é' # 🌡\n",
        "select 'a;'; -- note",
        "x = \"open\n# line two",
        "",
    ] {
        let job = layout(text, "py", 15.);
        assert_eq!(job.text, text);
        assert_eq!(
            job.sections
                .iter()
                .map(|s| &job.text[s.byte_range.clone()])
                .collect::<String>(),
            text
        );
    }
}
