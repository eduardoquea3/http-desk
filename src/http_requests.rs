use std::{fs, io, path::Path};

use crate::models::HttpRequest;

pub(crate) fn request_line(line: &str) -> Option<(String, String)> {
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let url = parts.next()?;
    if !matches!(
        method.as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    ) {
        return None;
    }

    Some((method, url.to_string()))
}

pub(crate) fn parse_http_requests(file: &str, contents: &str) -> Vec<HttpRequest> {
    let lines = contents.lines().collect::<Vec<_>>();
    let mut requests = Vec::new();
    let mut pending_label = None;
    let mut index = 0;

    while index < lines.len() {
        let trimmed = lines[index].trim();
        if let Some(label) = trimmed.strip_prefix("###") {
            pending_label = Some((label.trim().to_string(), index));
            index += 1;
            continue;
        }

        let Some((method, url)) = request_line(trimmed) else {
            index += 1;
            continue;
        };

        let request_line_number = index + 1;
        let (label, source_start) = pending_label
            .take()
            .unwrap_or_else(|| (String::new(), index));
        let mut source_lines = lines[source_start..=index]
            .iter()
            .map(|line| (*line).to_string())
            .collect::<Vec<_>>();
        let mut headers = Vec::new();
        let mut body = Vec::new();
        let mut reading_body = false;
        let mut next_index = index + 1;

        while next_index < lines.len() {
            let line = lines[next_index];
            let trimmed = line.trim();
            if trimmed.starts_with("###") || request_line(trimmed).is_some() {
                break;
            }

            source_lines.push(line.to_string());
            if trimmed.is_empty() {
                reading_body = true;
            } else if reading_body {
                body.push(line.to_string());
            } else if trimmed.contains(':') {
                headers.push(line.to_string());
            }
            next_index += 1;
        }

        requests.push(HttpRequest {
            file: file.to_string(),
            method: method.clone(),
            url: url.clone(),
            label: if label.is_empty() {
                format!("{method} {url}")
            } else {
                label
            },
            line: request_line_number,
            source_start_line: source_start + 1,
            source_lines,
            headers,
            body,
        });
        index = next_index;
    }

    requests
}

/// Rewrites the request line (1-based `line`) with a new method and URL,
/// keeping indentation, trailing tokens such as `HTTP/1.1`, and line endings.
pub(crate) fn replace_request_line(
    contents: &str,
    line: usize,
    method: &str,
    url: &str,
) -> Option<String> {
    let mut output = String::with_capacity(contents.len() + url.len());
    let mut replaced = false;

    for (index, segment) in contents.split_inclusive('\n').enumerate() {
        if index + 1 != line {
            output.push_str(segment);
            continue;
        }

        let body = segment.trim_end_matches(['\r', '\n']);
        let ending = &segment[body.len()..];
        let indent = &body[..body.len() - body.trim_start().len()];
        let rest = body
            .split_whitespace()
            .skip(2)
            .collect::<Vec<_>>()
            .join(" ");

        output.push_str(indent);
        output.push_str(method);
        output.push(' ');
        output.push_str(url);
        if !rest.is_empty() {
            output.push(' ');
            output.push_str(&rest);
        }
        output.push_str(ending);
        replaced = true;
    }

    replaced.then_some(output)
}

/// Applies an edited method, URL and optional title to a request in `contents`.
/// Returns the new file contents and the request line's new 1-based number
/// (it moves down by one when a `###` title line has to be inserted).
pub(crate) fn update_request(
    contents: &str,
    line: usize,
    source_start_line: usize,
    title: Option<&str>,
    method: &str,
    url: &str,
) -> Option<(String, usize)> {
    let replaced = replace_request_line(contents, line, method, url)?;
    let Some(title) = title else {
        return Some((replaced, line));
    };

    let has_label = source_start_line < line;
    let newline = if contents.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut output = String::with_capacity(replaced.len() + title.len() + 8);
    let mut new_line = line;

    for (index, segment) in replaced.split_inclusive('\n').enumerate() {
        let number = index + 1;
        if has_label && number == source_start_line {
            let body = segment.trim_end_matches(['\r', '\n']);
            let indent = &body[..body.len() - body.trim_start().len()];
            output.push_str(indent);
            output.push_str("### ");
            output.push_str(title);
            output.push_str(&segment[body.len()..]);
            continue;
        }
        if !has_label && number == line {
            output.push_str("### ");
            output.push_str(title);
            output.push_str(newline);
            new_line += 1;
        }
        output.push_str(segment);
    }

    Some((output, new_line))
}

pub(crate) fn requests_for_file(
    file: &str,
    requests: &[HttpRequest],
    filter: &str,
) -> Vec<HttpRequest> {
    let filter = filter.trim().to_lowercase();
    let file_matches = filter.is_empty() || file.to_lowercase().contains(&filter);

    requests
        .iter()
        .filter(|request| {
            request.file == file
                && (file_matches
                    || format!("{} {} {}", request.method, request.url, request.label)
                        .to_lowercase()
                        .contains(&filter))
        })
        .cloned()
        .collect()
}

pub(crate) fn http_requests_in(directory: &Path, files: &[String]) -> io::Result<Vec<HttpRequest>> {
    let mut requests = Vec::new();

    for file in files {
        let contents = fs::read_to_string(directory.join(file))?;
        requests.extend(parse_http_requests(file, &contents));
    }

    Ok(requests)
}

#[cfg(test)]
pub(crate) fn http_request_count(directory: &Path, files: &[String]) -> io::Result<usize> {
    Ok(http_requests_in(directory, files)?.len())
}
