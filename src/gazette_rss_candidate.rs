//! Candidate-only observation of the official Gazette legal-document RSS.
//! Never maps a notice slug or publication date to a verified legal document.
use quick_xml::{Reader, events::Event};
use std::collections::BTreeSet;

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ITEMS: usize = 50;
const NOTICE_PREFIX: &str = "https://congbao.chinhphu.vn/van-ban/";

#[derive(Debug, PartialEq, Eq)]
pub struct NoticeCandidate {
    pub title: String,
    pub notice_url: String,
    /// RSS publication time, not a legal issuance/effectivity date.
    pub published_raw: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    InvalidXml,
    UnsupportedShape,
    Limits,
    InvalidNotice,
}

#[derive(Default)]
struct Item {
    values: [Option<String>; 3],
}
fn field(name: &[u8]) -> Option<usize> {
    match name {
        b"title" => Some(0),
        b"link" => Some(1),
        b"pubDate" => Some(2),
        _ => None,
    }
}
fn finish(item: Item) -> Result<NoticeCandidate, Hold> {
    let [title, url, date] = item.values.map(|v| v.map(|s| s.trim().to_string()));
    let (Some(title), Some(notice_url), Some(published_raw)) = (title, url, date) else {
        return Err(Hold::InvalidNotice);
    };
    if title.is_empty()
        || title.len() > 4096
        || title
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>'))
        || published_raw.is_empty()
        || published_raw.len() > 128
        || !published_raw
            .bytes()
            .all(|b| b.is_ascii_graphic() || b == b' ')
        || !notice_url.strip_prefix(NOTICE_PREFIX).is_some_and(|slug| {
            !slug.is_empty()
                && slug.len() <= 512
                && !slug.contains("..")
                && slug
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        })
    {
        return Err(Hold::InvalidNotice);
    }
    Ok(NoticeCandidate {
        title,
        notice_url,
        published_raw,
    })
}
/// Source-only decoder. Callers must independently verify authority, attribution,
/// official identity, legal status and access/reuse rights before any other step.
pub fn observe_metadata(bytes: &[u8]) -> Result<Vec<NoticeCandidate>, Hold> {
    if bytes.len() > MAX_BYTES {
        return Err(Hold::Limits);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Hold::InvalidXml)?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().enable_all_checks(true);
    let mut stack = Vec::<Vec<u8>>::new();
    let (mut root, mut channel) = (false, false);
    let mut current: Option<Item> = None;
    let mut output = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        let event = reader.read_event().map_err(|_| Hold::InvalidXml)?;
        match event {
            Event::Start(e) => {
                let name = e.name().as_ref().as_bytes().to_vec();
                if stack.len() >= 16 {
                    return Err(Hold::Limits);
                }
                // Root RSS may have a version attribute but not a namespace;
                // no attributes on emitted field names (namespace ambiguity).
                let depth = stack.len();
                if depth == 0 {
                    if root || name != b"rss" {
                        return Err(Hold::UnsupportedShape);
                    }
                    root = true;
                    for a in e.attributes() {
                        let a = a.map_err(|_| Hold::InvalidXml)?;
                        if a.key.as_ref() != "version" {
                            return Err(Hold::UnsupportedShape);
                        }
                    }
                } else if depth == 1 {
                    if channel || name != b"channel" || e.attributes().next().is_some() {
                        return Err(Hold::UnsupportedShape);
                    }
                    channel = true;
                } else if depth == 2 && name == b"item" {
                    if output.len() >= MAX_ITEMS {
                        return Err(Hold::Limits);
                    }
                    if e.attributes().next().is_some() {
                        return Err(Hold::UnsupportedShape);
                    }
                    current = Some(Item::default());
                } else if let Some(item) = current.as_mut() {
                    if depth == 3 {
                        if let Some(i) = field(&name) {
                            if item.values[i].is_some() || e.attributes().next().is_some() {
                                return Err(Hold::UnsupportedShape);
                            }
                            item.values[i] = Some(String::new());
                        } else if !matches!(name.as_slice(), b"description" | b"guid") {
                            return Err(Hold::UnsupportedShape);
                        }
                    } else if depth > 3 && field(&stack[3]).is_some() {
                        return Err(Hold::UnsupportedShape);
                    }
                }
                stack.push(name);
            }
            Event::End(_) => {
                if stack.len() == 3 && stack.last().is_some_and(|s| s == b"item") {
                    let candidate = finish(current.take().ok_or(Hold::InvalidXml)?)?;
                    if !seen.insert(candidate.notice_url.clone()) {
                        return Err(Hold::InvalidNotice);
                    }
                    output.push(candidate);
                }
                stack.pop().ok_or(Hold::InvalidXml)?;
            }
            Event::Text(t) => {
                let content = t.xml10_content();
                if stack.len() < 3 && !content.trim().is_empty() {
                    return Err(Hold::InvalidXml);
                }
                append_field(&mut current, &stack, &content)?;
            }
            Event::CData(t) => append_field(&mut current, &stack, &t.xml10_content())?,
            Event::GeneralRef(r) => {
                let value = match r.resolve_char_ref().map_err(|_| Hold::InvalidXml)? {
                    Some(c) => c,
                    None => match r.as_ref().as_bytes() {
                        b"amp" => '&',
                        b"lt" => '<',
                        b"gt" => '>',
                        b"quot" => '"',
                        b"apos" => '\'',
                        _ => return Err(Hold::InvalidXml),
                    },
                };
                append_field(&mut current, &stack, value.encode_utf8(&mut [0; 4]))?;
            }
            Event::Eof => {
                if !stack.is_empty() || !root || !channel {
                    return Err(Hold::InvalidXml);
                }
                return Ok(output);
            }
            Event::Decl(_) | Event::Comment(_) => {}
            _ => return Err(Hold::InvalidXml), // DTD, PI and unsupported events fail closed.
        }
    }
}
fn append_field(current: &mut Option<Item>, stack: &[Vec<u8>], value: &str) -> Result<(), Hold> {
    if let Some(item) = current.as_mut()
        && stack.len() == 4
        && let Some(i) = field(&stack[3])
    {
        let output = item.values[i].as_mut().ok_or(Hold::InvalidXml)?;
        if output.len() + value.len() > 4096 {
            return Err(Hold::Limits);
        }
        output.push_str(value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_notice_only() {
        let xml = br#"<rss version="2.0"><channel><title>Fixture</title><description>omit</description><item><title>Fixture A &amp; B</title><link>https://congbao.chinhphu.vn/van-ban/fictional-42</link><pubDate>Fri, 01 Jan 2027 00:00:00 GMT</pubDate><description><![CDATA[ignored <b>body</b>]]></description><guid>ignored</guid></item></channel></rss>"#;
        let candidates = observe_metadata(xml).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].title, "Fixture A & B");
        assert_eq!(
            candidates[0].notice_url,
            format!("{NOTICE_PREFIX}fictional-42")
        );
        assert_eq!(candidates[0].published_raw, "Fri, 01 Jan 2027 00:00:00 GMT");
        assert!(
            observe_metadata(b"<!DOCTYPE rss [<!ENTITY x SYSTEM 'file:///blocked'>]><rss/>")
                .is_err()
        );
        let foreign = std::str::from_utf8(xml)
            .unwrap()
            .replace(NOTICE_PREFIX, "https://external.invalid/");
        assert_eq!(
            observe_metadata(foreign.as_bytes()),
            Err(Hold::InvalidNotice)
        );
    }
}
