//! Markdown images: an image is structure with an alt text, and the configured
//! `image_mode` decides what the listener hears around it.
//!
//! The alt text stays live for the later phases by unwrapping the markers
//! separately, the same reason links and emphasis are unpacked in passes rather
//! than replaced whole. The image title is never spoken.
//!
//! The seam is left as written: `Skip` can leave two spaces where the image
//! stood, and `Describe` adds no punctuation after the alt. Both are cosmetic
//! for synthesis, and the surrounding sentence owns its punctuation — revisit
//! here if a later phase starts depending on the exact seam.

use crate::pipeline::tracked_text::TrackedText;
use regex::Regex;
use std::sync::OnceLock;

/// Controls how an inline Markdown image is narrated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageMode {
    /// Drop the image; a space keeps a word glued to it apart.
    Skip,
    /// Speak «Картинка с описанием: <alt>», or «Картинка без описания» when the
    /// alt is empty.
    #[default]
    Describe,
    /// The description followed by «Ссылка: <url>».
    DescribeLink,
}

impl ImageMode {
    /// Parse an `image_mode` config value; unknown values fall back to the
    /// product default.
    pub fn from_config(value: &str) -> Self {
        match value {
            "skip" => ImageMode::Skip,
            "describe_link" => ImageMode::DescribeLink,
            _ => ImageMode::Describe,
        }
    }

    /// Canonical config string for this mode.
    pub fn as_config_str(self) -> &'static str {
        match self {
            ImageMode::Skip => "skip",
            ImageMode::Describe => "describe",
            ImageMode::DescribeLink => "describe_link",
        }
    }
}

const WITH_DESCRIPTION: &str = "Картинка с описанием: ";
const WITHOUT_DESCRIPTION: &str = "Картинка без описания";
const LINK_LABEL: &str = ". Ссылка: ";

/// An inline image: `![alt](url "title")`.
///
/// The destination group deliberately stops at the first `)`: a URL or title
/// carrying a closing parenthesis is outside the accepted syntax, same as the
/// previous inline rule.
fn re_image() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"!\[([^\]]*)\]\(([^)]*)\)").expect("valid regex"))
}

/// Rewrite every inline image in `tracked` according to `mode`.
pub fn normalize(tracked: &mut TrackedText, mode: ImageMode) {
    // Most texts carry no images; skip the copy and the regex scan then.
    if !tracked.text().contains("![") {
        return;
    }
    let snapshot = tracked.text().to_string();
    let mut ranges: Vec<(usize, usize, String)> = Vec::with_capacity(16);
    for caps in re_image().captures_iter(&snapshot) {
        let whole = caps.get(0).expect("whole match");
        let alt = caps.get(1).expect("alt capture");
        let glued = snapshot[..whole.start()]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace());
        let lead = if glued { " " } else { "" };
        let alt_text = alt.as_str();
        let trimmed = alt_text.trim();
        if trimmed.is_empty() {
            match mode {
                ImageMode::Skip => {
                    ranges.push((whole.start(), whole.end(), lead.to_string()));
                }
                ImageMode::Describe => {
                    ranges.push((
                        whole.start(),
                        whole.end(),
                        format!("{lead}{WITHOUT_DESCRIPTION}"),
                    ));
                }
                ImageMode::DescribeLink => match image_destination(&caps) {
                    Some((start, end)) if start < end => {
                        ranges.push((
                            whole.start(),
                            start,
                            format!("{lead}{WITHOUT_DESCRIPTION}{LINK_LABEL}"),
                        ));
                        ranges.push((end, whole.end(), String::new()));
                    }
                    _ => {
                        ranges.push((
                            whole.start(),
                            whole.end(),
                            format!("{lead}{WITHOUT_DESCRIPTION}"),
                        ));
                    }
                },
            }
            continue;
        }
        let keep_start = alt.start() + (alt_text.len() - alt_text.trim_start().len());
        let keep_end = alt.end() - (alt_text.len() - alt_text.trim_end().len());
        match mode {
            ImageMode::Skip => {
                ranges.push((whole.start(), whole.end(), lead.to_string()));
            }
            ImageMode::Describe => {
                ranges.push((
                    whole.start(),
                    keep_start,
                    format!("{lead}{WITH_DESCRIPTION}"),
                ));
                ranges.push((keep_end, whole.end(), String::new()));
            }
            ImageMode::DescribeLink => {
                ranges.push((
                    whole.start(),
                    keep_start,
                    format!("{lead}{WITH_DESCRIPTION}"),
                ));
                match image_destination(&caps) {
                    Some((start, end)) if start < end => {
                        ranges.push((keep_end, start, LINK_LABEL.to_string()));
                        ranges.push((end, whole.end(), String::new()));
                    }
                    _ => {
                        ranges.push((keep_end, whole.end(), String::new()));
                    }
                }
            }
        }
    }
    tracked.replace_byte_ranges_around_replacements(ranges);
}

/// Byte range of the destination inside the image's parentheses.
///
/// A `<...>` destination is unwrapped; otherwise the destination ends at the
/// first whitespace, so a quoted or parenthesized title stays out of it.
fn image_destination(caps: &regex::Captures<'_>) -> Option<(usize, usize)> {
    let inner = caps.get(2)?;
    let text = inner.as_str();
    let base = inner.start();
    let start = text.len() - text.trim_start().len();
    if start >= text.len() {
        return None;
    }
    let rest = &text[start..];
    if let Some(after) = rest.strip_prefix('<') {
        let end = after.find('>')?;
        Some((base + start + 1, base + start + 1 + end))
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some((base + start, base + start + end))
    }
}
