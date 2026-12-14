#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Heading(u8),
    Paragraph,
    BlockQuote,
    Image { src: String, width: u32, height: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextBlock {
    pub kind: BlockKind,
    pub text: String,
    pub char_start: u32,
    pub thought_count: u16,
}

pub fn parse_weread_html(html: &str) -> Vec<TextBlock> {
    let mut blocks = Vec::new();
    let mut current: Option<(BlockKind, String, u16)> = None;
    let mut chars_seen = 0u32;
    let mut pos = 0usize;
    let mut skip: Option<String> = None;

    while pos < html.len() {
        if let Some(ref name) = skip {
            let needle = if name == "script" { "</script" } else { "</style" };
            if let Some(found) = html[pos..].to_ascii_lowercase().find(needle) {
                pos += found;
                skip = None;
            } else {
                break;
            }
        }
        if pos >= html.len() {
            break;
        }
        if html.as_bytes()[pos] == b'<' {
            if let Some(end_rel) = html[pos + 1..].find('>') {
                let end = pos + 1 + end_rel;
                let raw = &html[pos + 1..end];
                let closing = raw.trim_start().starts_with('/');
                let inner = raw.trim().trim_start_matches('/').trim();
                let mut pieces = inner.splitn(2, char::is_whitespace);
                let name = pieces.next().unwrap_or("").to_ascii_lowercase();
                let attrs = pieces.next().unwrap_or("");
                if name == "script" || name == "style" {
                    if !closing {
                        skip = Some(name);
                    }
                } else if closing {
                    if matches!(name.as_str(), "p" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                        finish(&mut blocks, &mut current, &mut chars_seen);
                    }
                } else if name == "br" {
                    append_text(&mut current, "\n");
                } else if name == "img" {
                    finish(&mut blocks, &mut current, &mut chars_seen);
                    let src = attr(attrs, "src").unwrap_or_default();
                    let width = attr(attrs, "width").and_then(|v| v.parse().ok()).unwrap_or(0);
                    let height = attr(attrs, "height").and_then(|v| v.parse().ok()).unwrap_or(0);
                    blocks.push(TextBlock { kind: BlockKind::Image { src, width, height }, text: String::new(), char_start: chars_seen, thought_count: 0 });
                } else if name == "p" || name == "blockquote" || (name.len() == 2 && name.starts_with('h') && name.as_bytes()[1].is_ascii_digit()) {
                    finish(&mut blocks, &mut current, &mut chars_seen);
                    let kind = if name == "p" { BlockKind::Paragraph } else if name == "blockquote" { BlockKind::BlockQuote } else { BlockKind::Heading(name.as_bytes()[1] - b'0') };
                    current = Some((kind, String::new(), 0));
                } else if name == "span" {
                    if let Some(value) = attr(attrs, "data-thought-count").and_then(|v| v.parse::<u16>().ok()) {
                        if let Some(ref mut block) = current { block.2 = value; }
                    }
                }
                pos = end + 1;
                continue;
            }
        }
        let next = html[pos..].find('<').unwrap_or(html.len() - pos);
        let piece = decode_entities(&html[pos..pos + next]);
        append_text(&mut current, &piece);
        pos += next;
    }
    finish(&mut blocks, &mut current, &mut chars_seen);
    if blocks.is_empty() && !html.is_empty() {
        blocks.push(TextBlock { kind: BlockKind::Paragraph, text: decode_entities(html), char_start: 0, thought_count: 0 });
    }
    blocks
}

fn append_text(current: &mut Option<(BlockKind, String, u16)>, text: &str) {
    if let Some(ref mut block) = current { block.1.push_str(text); }
}

fn finish(blocks: &mut Vec<TextBlock>, current: &mut Option<(BlockKind, String, u16)>, chars_seen: &mut u32) {
    if let Some((kind, text, thought_count)) = current.take() {
        if !text.is_empty() {
            blocks.push(TextBlock { kind, text: text.clone(), char_start: *chars_seen, thought_count });
            *chars_seen = chars_seen.saturating_add(text.chars().count() as u32);
        }
    }
}

fn attr(attrs: &str, wanted: &str) -> Option<String> {
    for part in attrs.split_whitespace() {
        let mut pair = part.splitn(2, '=');
        if pair.next()?.eq_ignore_ascii_case(wanted) {
            return Some(pair.next().unwrap_or("").trim_matches(|c| c == '"' || c == '\'').to_string());
        }
    }
    None
}

fn decode_entities(input: &str) -> String {
    input.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">")
        .replace("&amp;", "&").replace("&quot;", "\"")
}
