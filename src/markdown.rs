use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

pub struct RenderedMarkdown {
    pub html: String,
    pub excerpt: String,
    pub reading_time_min: usize,
}

/// Renders Markdown to HTML with GitHub-Flavored Markdown extensions
/// and extracts a plain-text excerpt + reading time estimate.
pub fn render_markdown(markdown: &str) -> RenderedMarkdown {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);

    let mut plain_text = String::new();
    let mut first_paragraph = String::new();
    let mut in_paragraph = false;
    let mut captured_first_para = false;
    let mut in_heading = false;

    let events: Vec<Event<'_>> = parser
        .inspect(|event| match event {
            Event::Start(Tag::Paragraph) => {
                in_paragraph = true;
            }
            Event::End(TagEnd::Paragraph) => {
                in_paragraph = false;
                if !first_paragraph.trim().is_empty() {
                    captured_first_para = true;
                }
            }
            Event::Start(Tag::Heading { .. }) => {
                in_heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                plain_text.push(' ');
            }
            Event::Text(t) | Event::Code(t) => {
                plain_text.push_str(t);
                plain_text.push(' ');
                if in_paragraph && !captured_first_para && !in_heading {
                    first_paragraph.push_str(t);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                plain_text.push(' ');
                if in_paragraph && !captured_first_para && !in_heading {
                    first_paragraph.push(' ');
                }
            }
            _ => {}
        })
        .collect();

    let mut html_output = String::new();
    html::push_html(&mut html_output, events.into_iter());

    let word_count = plain_text.split_whitespace().count();
    let reading_time_min = (word_count / 200).max(1);
    let excerpt = truncate_chars(first_paragraph.trim(), 170);

    RenderedMarkdown {
        html: html_output,
        excerpt,
        reading_time_min,
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut count = 0;
    let mut end_byte = text.len();
    for (idx, _) in text.char_indices() {
        if count == max_chars {
            end_byte = idx;
            break;
        }
        count += 1;
    }

    if end_byte < text.len() {
        let slice = text[..end_byte].trim_end();
        format!("{slice}...")
    } else {
        text.to_string()
    }
}
