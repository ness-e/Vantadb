//! SSE stream interception (MEM-51 / D46): buffer an upstream
//! `text/event-stream` response, accumulate its deltas into ONE complete
//! assistant message, then decide whether any Vanta memory tool was invoked.
//!
//! Deliberately manual byte-level parsing over the buffered payload (no
//! eventsource-stream dep): we only ever parse streams we fully own, so a
//! simple `data:` line scanner is enough. Non-SSE responses never reach this.

use axum::body::Body;
use bytes::Bytes;
use serde_json::Value;

use crate::error::ProxyError;

pub(crate) use axum::http;

/// One reconstructed tool call from the accumulated message. `arguments` is
/// the raw JSON string exactly as the model emitted it (OpenAI deltas carry a
/// JSON string; Anthropic's `input_json_delta` partials concatenate to one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolCallAcc {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// Complete assistant message accumulated from an SSE stream.
#[derive(Debug, Default, Clone)]
pub(crate) struct Accumulated {
    /// Concatenated text deltas (`delta.content` / `text_delta`).
    pub text: String,
    /// Tool calls in emission order (OpenAI fragments merged by `index`;
    /// Anthropic `tool_use` blocks by block index).
    pub tool_calls: Vec<ToolCallAcc>,
    /// Anthropic content blocks ready for history reconstruction (empty for
    /// OpenAI, whose assistant message is rebuilt from text + tool_calls).
    pub blocks: Vec<Value>,
}

/// Maximum bytes buffered from an upstream SSE stream for memory-tool
/// interception (4 MiB — matches `cache::MAX_CACHEABLE_BODY_BYTES` and
/// `server::MAX_TRANSLATED_RESPONSE_BYTES`).
pub(crate) const MAX_SSE_CAPTURE_BYTES: usize = 4 * 1024 * 1024;

/// Unbuffered remainder of an upstream SSE stream captured after hitting
/// [`MAX_SSE_CAPTURE_BYTES`].
pub(crate) struct StreamTail {
    pub first_chunk: Bytes,
    pub rest: axum::body::BodyDataStream,
}

impl std::fmt::Debug for StreamTail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamTail")
            .field("first_chunk_len", &self.first_chunk.len())
            .finish_non_exhaustive()
    }
}

/// Buffered stream: original chunk boundaries (for verbatim replay) plus the
/// concatenated bytes (for parsing). Both share one refcounted `Bytes`
/// allocation (single copy, no 2× RAM overhead).
#[derive(Debug, Default)]
pub(crate) struct StreamCapture {
    pub chunks: Vec<Bytes>,
    pub full: Bytes,
    /// `true` when the upstream stream exceeded [`MAX_SSE_CAPTURE_BYTES`] and
    /// capture stopped at the last intact chunk boundary. When `true`, `full`
    /// is left empty so no partial or multi-event-truncated memory tool call
    /// can be extracted or executed, and `tail` carries the unbuffered
    /// remainder for verbatim streaming.
    pub truncated: bool,
    pub tail: Option<StreamTail>,
}

/// Drain a response body into memory up to [`MAX_SSE_CAPTURE_BYTES`],
/// preserving chunk boundaries.
///
/// # Errors
/// [`ProxyError::Forward`] if the underlying stream errors mid-flight (the
/// client gets a typed error response, never a panic).
pub(crate) async fn drain(body: Body) -> Result<StreamCapture, ProxyError> {
    drain_with_cap(body, MAX_SSE_CAPTURE_BYTES).await
}

/// Drain a response body into memory up to `cap` bytes, preserving intact
/// chunk boundaries and sharing a single backing allocation between `full`
/// and `chunks`.
///
/// If adding the next chunk would exceed `cap`, capture stops before that
/// chunk (never slicing a `Bytes` chunk), emits `tracing::warn!`, marks
/// `truncated = true`, leaves `full` empty so callers cannot extract or
/// execute a partial or mid-arguments tool call, and stores the overflow chunk
/// plus remaining stream in `tail` for verbatim streaming.
async fn drain_with_cap(body: Body, cap: usize) -> Result<StreamCapture, ProxyError> {
    use futures::StreamExt;
    let mut buf = Vec::new();
    let mut boundaries = Vec::new();
    let mut truncated = false;
    let mut tail = None;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ProxyError::Forward(format!("stream read: {e}")))?;
        let exceeds_cap = buf
            .len()
            .checked_add(chunk.len())
            .is_none_or(|next_len| next_len > cap);
        if exceeds_cap {
            truncated = true;
            tracing::warn!(
                cap,
                buffered = buf.len(),
                chunk_bytes = chunk.len(),
                "SSE capture cap reached; stopping capture, disabling tool interception, and streaming remainder verbatim"
            );
            tail = Some(StreamTail {
                first_chunk: chunk,
                rest: stream,
            });
            break;
        }
        buf.extend_from_slice(&chunk);
        boundaries.push(buf.len());
    }
    let shared = Bytes::from(buf);
    let mut start = 0;
    let mut chunks = Vec::with_capacity(boundaries.len());
    for end in boundaries {
        chunks.push(shared.slice(start..end));
        start = end;
    }
    let full = if truncated { Bytes::new() } else { shared };
    Ok(StreamCapture {
        chunks,
        full,
        truncated,
        tail,
    })
}

/// Replay a [`StreamCapture`] verbatim under the original status/headers,
/// streaming any unbuffered [`StreamTail`] after the captured prefix without
/// buffering it in memory.
pub(crate) fn replay_capture(
    parts: http::response::Parts,
    captured: StreamCapture,
) -> axum::response::Response<Body> {
    use futures::{stream, StreamExt};
    let prefix = stream::iter(captured.chunks.into_iter().map(Ok::<Bytes, std::io::Error>));
    let body = match captured.tail {
        Some(tail) => {
            let first = stream::once(async move { Ok::<Bytes, std::io::Error>(tail.first_chunk) });
            let rest = tail.rest.map(|item| item.map_err(std::io::Error::other));
            Body::from_stream(prefix.chain(first).chain(rest))
        }
        None => Body::from_stream(prefix),
    };
    axum::response::Response::from_parts(parts, body)
}

/// Replay buffered chunks verbatim under the original status/headers.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn replay(
    parts: http::response::Parts,
    chunks: Vec<Bytes>,
) -> axum::response::Response<Body> {
    use futures::stream;
    let body = Body::from_stream(stream::iter(
        chunks
            .into_iter()
            .map(Ok::<Bytes, std::convert::Infallible>),
    ));
    axum::response::Response::from_parts(parts, body)
}

/// Extract every complete (`\n\n`-terminated) `data:` JSON payload from a
/// buffered SSE body, in order. Tolerates CRLF, multi-line data fields,
/// `[DONE]` sentinels and garbage lines (skipped silently — a malformed event
/// must never kill the wire). Any unterminated trailing fragment is dropped
/// with a warning so partial events are never parsed.
pub(crate) fn data_events(full: &[u8]) -> Vec<Value> {
    let text = String::from_utf8_lossy(full).replace("\r\n", "\n");
    let Some(end) = text.rfind("\n\n") else {
        if !text.trim().is_empty() {
            tracing::warn!(
                tail_bytes = text.len(),
                "dropping incomplete trailing SSE event"
            );
        }
        return Vec::new();
    };
    let tail = &text[end + 2..];
    if !tail.trim().is_empty() {
        tracing::warn!(
            tail_bytes = tail.len(),
            "dropping incomplete trailing SSE event"
        );
    }
    let mut events = Vec::new();
    for raw_event in text[..end].split("\n\n") {
        let mut data_lines = Vec::new();
        for line in raw_event.split('\n') {
            if let Some(rest) = line.strip_prefix("data:") {
                data_lines.push(rest.strip_prefix(' ').unwrap_or(rest));
            }
        }
        if data_lines.is_empty() {
            continue;
        }
        let payload = data_lines.join("\n");
        let trimmed = payload.trim();
        if trimmed.is_empty() || trimmed == "[DONE]" {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(&payload) {
            events.push(value);
        }
    }
    events
}

/// Reconstruct the complete assistant message from OpenAI Chat Completions
/// SSE chunks (`choices[0].delta` fragments merged by tool-call `index`).
pub(crate) fn openai_message(events: &[Value]) -> Accumulated {
    let mut acc = Accumulated::default();
    for ev in events {
        let Some(choice) = ev
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
        else {
            continue;
        };
        if let Some(content) = choice.pointer("/delta/content").and_then(Value::as_str) {
            acc.text.push_str(content);
        }
        let Some(frags) = choice
            .pointer("/delta/tool_calls")
            .and_then(Value::as_array)
        else {
            continue;
        };
        for frag in frags {
            let idx = frag.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
            while acc.tool_calls.len() <= idx {
                acc.tool_calls.push(ToolCallAcc {
                    id: String::new(),
                    name: String::new(),
                    arguments: String::new(),
                });
            }
            let slot = &mut acc.tool_calls[idx];
            if let Some(id) = frag.get("id").and_then(Value::as_str) {
                if !id.is_empty() {
                    slot.id = id.to_string();
                }
            }
            if let Some(name) = frag.pointer("/function/name").and_then(Value::as_str) {
                if !name.is_empty() {
                    slot.name = name.to_string();
                }
            }
            if let Some(args) = frag.pointer("/function/arguments").and_then(Value::as_str) {
                slot.arguments.push_str(args);
            }
        }
    }
    acc.tool_calls.retain(|c| !c.name.is_empty());
    acc
}

/// Reconstruct the complete assistant message from Anthropic Messages SSE
/// events (`content_block_start` / `content_block_delta`).
pub(crate) fn anthropic_message(events: &[Value]) -> Accumulated {
    #[derive(Default)]
    struct BlockAcc {
        tool_use: bool,
        /// Text deltas, or the raw JSON argument string for tool_use blocks.
        text: String,
        id: String,
        name: String,
    }
    let mut blocks: Vec<BlockAcc> = Vec::new();
    for ev in events {
        match ev.get("type").and_then(Value::as_str) {
            Some("content_block_start") => {
                let idx = ev.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                while blocks.len() <= idx {
                    blocks.push(BlockAcc::default());
                }
                let start = ev.get("content_block").cloned().unwrap_or(Value::Null);
                let slot = &mut blocks[idx];
                slot.tool_use = start.get("type").and_then(Value::as_str) == Some("tool_use");
                if let Some(id) = start.get("id").and_then(Value::as_str) {
                    slot.id = id.to_string();
                }
                if let Some(name) = start.get("name").and_then(Value::as_str) {
                    slot.name = name.to_string();
                }
                if let Some(text) = start.get("text").and_then(Value::as_str) {
                    slot.text.push_str(text);
                }
            }
            Some("content_block_delta") => {
                let idx = ev.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                if idx >= blocks.len() {
                    continue;
                }
                let delta = ev.get("delta").cloned().unwrap_or(Value::Null);
                let slot = &mut blocks[idx];
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = delta.get("text").and_then(Value::as_str) {
                            slot.text.push_str(t);
                        }
                    }
                    Some("input_json_delta") => {
                        if let Some(p) = delta.get("partial_json").and_then(Value::as_str) {
                            slot.text.push_str(p);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    let mut acc = Accumulated::default();
    for block in blocks {
        if block.tool_use {
            acc.blocks.push(serde_json::json!({
                "type": "tool_use",
                "id": block.id,
                "name": block.name,
                "input": serde_json::from_str::<Value>(&block.text)
                    .unwrap_or_else(|_| serde_json::json!({})),
            }));
            acc.tool_calls.push(ToolCallAcc {
                id: block.id,
                name: block.name,
                arguments: block.text,
            });
        } else {
            acc.blocks
                .push(serde_json::json!({ "type": "text", "text": block.text }));
            acc.text.push_str(&block.text);
        }
    }
    acc
}

/// Reconstruct the assistant message from OpenAI Responses SSE
/// (`response.output_item.added` / `response.function_call_arguments.delta` /
/// `response.output_text.delta`).
///
/// Unknown event types are skipped: a shape drift degrades to "no calls"
/// (fail-open verbatim replay), never an error.
pub(crate) fn responses_message(events: &[Value]) -> Accumulated {
    let mut acc = Accumulated::default();
    for ev in events {
        match ev.get("type").and_then(Value::as_str) {
            Some("response.output_text.delta") => {
                if let Some(d) = ev.get("delta").and_then(Value::as_str) {
                    acc.text.push_str(d);
                }
            }
            Some("response.output_item.added") => {
                let item = ev.get("item").cloned().unwrap_or(Value::Null);
                if item.get("type").and_then(Value::as_str) != Some("function_call") {
                    continue;
                }
                let id = item
                    .get("call_id")
                    .or_else(|| item.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let arguments = item
                    .get("arguments")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                acc.tool_calls.push(ToolCallAcc {
                    id,
                    name,
                    arguments,
                });
            }
            Some("response.function_call_arguments.delta") => {
                if let Some(d) = ev.get("delta").and_then(Value::as_str) {
                    if let Some(last) = acc.tool_calls.last_mut() {
                        last.arguments.push_str(d);
                    }
                }
            }
            Some("response.output_item.done") => {
                // Fallback: full arguments when deltas were missed.
                let item = ev.get("item").cloned().unwrap_or(Value::Null);
                if item.get("type").and_then(Value::as_str) != Some("function_call") {
                    continue;
                }
                let id = item
                    .get("call_id")
                    .or_else(|| item.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if let Some(slot) = acc.tool_calls.iter_mut().find(|c| c.id == id) {
                    if slot.arguments.is_empty() {
                        if let Some(args) = item.get("arguments").and_then(Value::as_str) {
                            slot.arguments.push_str(args);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    acc.tool_calls.retain(|c| !c.name.is_empty());
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events_of(body: &str) -> Vec<Value> {
        data_events(body.as_bytes())
    }

    #[test]
    fn data_events_parses_skips_sentinels_and_garbage() {
        let body = "data: {\"a\":1}\n\ndata: [DONE]\n\n: comment\n\ndata: not json\n\n";
        let events = events_of(body);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["a"], 1);
    }

    #[test]
    fn data_events_handles_crlf_and_multiline_data() {
        // CRLF endings + a payload split across two data lines (joined by \n
        // it is no longer valid JSON → skipped; a joined string field works).
        let body = "data: {\"text\": \"line1\\nline2\"}\r\n\r\ndata: {\"ok\":true}\r\n\r\n";
        let events = events_of(body);
        assert_eq!(events.len(), 2);
        assert_eq!(events[1]["ok"], true);
    }

    #[test]
    fn openai_message_accumulates_content_and_fragmented_arguments() {
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"Hel\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_9\",",
            "\"type\":\"function\",\"function\":{\"name\":\"vanta_memory_capture\",\"arguments\":\"\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
            "\"function\":{\"arguments\":\"{\\\"text\\\":\\\"hi\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: [DONE]\n\n",
        );
        let acc = openai_message(&events_of(body));
        assert_eq!(acc.text, "Hello");
        assert_eq!(acc.tool_calls.len(), 1);
        assert_eq!(acc.tool_calls[0].id, "call_9");
        assert_eq!(acc.tool_calls[0].name, "vanta_memory_capture");
        assert_eq!(acc.tool_calls[0].arguments, r#"{"text":"hi"}"#);
    }

    #[test]
    fn anthropic_message_accumulates_text_and_tool_use_blocks() {
        let body = concat!(
            "data: {\"type\":\"message_start\"}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"thinking\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"vanta_memory_search\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"query\\\":\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\"prefs\\\"}\"}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let acc = anthropic_message(&events_of(body));
        assert_eq!(acc.text, "thinking");
        assert_eq!(acc.blocks.len(), 2);
        assert_eq!(acc.tool_calls.len(), 1);
        assert_eq!(acc.tool_calls[0].id, "toolu_1");
        assert_eq!(acc.tool_calls[0].name, "vanta_memory_search");
        assert_eq!(acc.tool_calls[0].arguments, r#"{"query":"prefs"}"#);
        assert_eq!(acc.blocks[1]["input"]["query"], "prefs");
    }

    #[test]
    fn drain_replays_chunks_verbatim() {
        use futures::StreamExt;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async move {
            let captured = drain(Body::from_stream(futures::stream::iter([
                Ok::<_, std::convert::Infallible>(Bytes::from("a")),
                Ok(Bytes::from("b")),
            ])))
            .await
            .expect("drain");
            assert!(!captured.truncated);
            assert_eq!(captured.full.as_ref(), b"ab");
            assert_eq!(captured.chunks.len(), 2);
            assert_eq!(captured.chunks[0].as_ptr(), captured.full.as_ptr());
            assert_eq!(captured.chunks[1].as_ptr(), captured.full[1..].as_ptr());

            let (parts, _) = axum::response::Response::new(Body::empty()).into_parts();
            let replayed = replay(parts, captured.chunks);
            let mut stream = replayed.into_body().into_data_stream();
            let mut got = Vec::new();
            while let Some(chunk) = stream.next().await {
                got.push(chunk.expect("chunk"));
            }
            assert_eq!(got, vec![Bytes::from("a"), Bytes::from("b")]);
        });
    }

    #[test]
    fn drain_with_cap_exact_fit_is_not_truncated() {
        use futures::StreamExt;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async move {
            let captured = drain_with_cap(
                Body::from_stream(futures::stream::iter([
                    Ok::<_, std::convert::Infallible>(Bytes::from("abc")),
                    Ok(Bytes::from("de")),
                ])),
                5,
            )
            .await
            .expect("drain");
            assert!(!captured.truncated);
            assert!(captured.tail.is_none());
            assert_eq!(captured.full.as_ref(), b"abcde");
            assert_eq!(captured.chunks, vec![Bytes::from("abc"), Bytes::from("de")]);

            let (parts, _) = axum::response::Response::new(Body::empty()).into_parts();
            let replayed = replay_capture(parts, captured);
            let mut stream = replayed.into_body().into_data_stream();
            let mut got = Vec::new();
            while let Some(chunk) = stream.next().await {
                got.push(chunk.expect("chunk"));
            }
            assert_eq!(got, vec![Bytes::from("abc"), Bytes::from("de")]);
        });
    }

    #[test]
    fn drain_with_cap_truncates_at_chunk_boundary_without_slicing() {
        use futures::StreamExt;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async move {
            let captured = drain_with_cap(
                Body::from_stream(futures::stream::iter([
                    Ok::<_, std::convert::Infallible>(Bytes::from("abc")),
                    Ok(Bytes::from("def")),
                    Ok(Bytes::from("ghi")),
                ])),
                5,
            )
            .await
            .expect("drain");
            assert!(captured.truncated);
            assert!(captured.full.is_empty());
            assert!(captured.tail.is_some());
            assert_eq!(captured.chunks, vec![Bytes::from("abc")]);

            let (parts, _) = axum::response::Response::new(Body::empty()).into_parts();
            let replayed = replay_capture(parts, captured);
            let mut stream = replayed.into_body().into_data_stream();
            let mut got = Vec::new();
            while let Some(chunk) = stream.next().await {
                got.push(chunk.expect("chunk"));
            }
            assert_eq!(
                got,
                vec![Bytes::from("abc"), Bytes::from("def"), Bytes::from("ghi")]
            );
        });
    }

    #[test]
    fn drain_with_cap_oversized_first_chunk_buffers_nothing() {
        use futures::StreamExt;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async move {
            let captured = drain_with_cap(
                Body::from_stream(futures::stream::iter([
                    Ok::<_, std::convert::Infallible>(Bytes::from("abcdef")),
                    Ok(Bytes::from("ghi")),
                ])),
                5,
            )
            .await
            .expect("drain");
            assert!(captured.truncated);
            assert!(captured.full.is_empty());
            assert!(captured.chunks.is_empty());
            assert!(captured.tail.is_some());

            let (parts, _) = axum::response::Response::new(Body::empty()).into_parts();
            let replayed = replay_capture(parts, captured);
            let mut stream = replayed.into_body().into_data_stream();
            let mut got = Vec::new();
            while let Some(chunk) = stream.next().await {
                got.push(chunk.expect("chunk"));
            }
            assert_eq!(got, vec![Bytes::from("abcdef"), Bytes::from("ghi")]);
        });
    }

    #[test]
    fn drain_with_cap_prevents_partial_tool_call_extraction() {
        use futures::StreamExt;
        let chunk1 = concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",",
            "\"type\":\"function\",\"function\":{\"name\":\"vanta_memory_capture\",\"arguments\":\"\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
            "\"function\":{\"arguments\":\"{\\\"text\\\":\\\"hel\"}}]}}]}\n\n",
        );
        let chunk2 = concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
            "\"function\":{\"arguments\":\"lo\\\"}\"}}]}}]}\n\n",
            "data: [DONE]\n\n",
        );
        // Sanity check: even chunk1 alone contains valid SSE events whose
        // partial arguments would otherwise trigger memory_tools::extract with {}.
        let unguarded_events = data_events(chunk1.as_bytes());
        assert_eq!(
            crate::memory_tools::extract(&openai_message(&unguarded_events)).len(),
            1
        );

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async move {
            let captured = drain_with_cap(
                Body::from_stream(futures::stream::iter([
                    Ok::<_, std::convert::Infallible>(Bytes::from_static(chunk1.as_bytes())),
                    Ok(Bytes::from_static(chunk2.as_bytes())),
                ])),
                chunk1.len(),
            )
            .await
            .expect("drain");
            assert!(captured.truncated);
            assert!(captured.tail.is_some());
            assert_eq!(captured.chunks, vec![Bytes::from_static(chunk1.as_bytes())]);
            let events = data_events(&captured.full);
            assert!(events.is_empty());
            assert!(crate::memory_tools::extract(&openai_message(&events)).is_empty());

            let (parts, _) = axum::response::Response::new(Body::empty()).into_parts();
            let replayed = replay_capture(parts, captured);
            let mut stream = replayed.into_body().into_data_stream();
            let mut got = Vec::new();
            while let Some(chunk) = stream.next().await {
                got.extend_from_slice(&chunk.expect("chunk"));
            }
            let expected = format!("{chunk1}{chunk2}");
            assert_eq!(got, expected.as_bytes());
        });
    }

    #[test]
    fn data_events_drops_incomplete_trailing_event() {
        let with_malformed_tail = "data: {\"a\":1}\n\ndata: {\"b\":";
        let events = events_of(with_malformed_tail);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["a"], 1);

        let with_unterminated_valid_json = "data: {\"a\":1}\n\ndata: {\"b\":2}";
        let events = events_of(with_unterminated_valid_json);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["a"], 1);

        assert!(events_of("data: {\"only\":1}").is_empty());
        assert!(events_of("").is_empty());
    }
}
