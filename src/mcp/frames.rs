// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Bound stdin independently of execution. Cancellation must still arrive while
//! a tool runs, but workspace operations must stay ordered on one worker.
use super::{Value, failure};
use std::{
    io::{self, BufRead, Read, Write},
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
};

const FRAME_LIMIT: u64 = 1024 * 1024;
const QUEUE: usize = 16;

struct Request {
    message: Value,
    cancelled: Arc<AtomicBool>,
}

type Frame = Result<Request, Value>;

fn read(mut input: impl BufRead, tx: SyncSender<Frame>) -> io::Result<()> {
    // Weak references make completed requests ineligible for later cancellation,
    // including when a client reuses an ID after receiving a response.
    let mut pending = Vec::<(Value, Weak<AtomicBool>)>::new();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let n = input
            .by_ref()
            .take(FRAME_LIMIT + 1)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        let frame = if n as u64 > FRAME_LIMIT {
            if !bytes.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            Err(failure(Value::Null, -32600, "message exceeds 1 MiB"))
        } else if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        } else if let Ok(message) = serde_json::from_slice::<Value>(&bytes) {
            pending.retain(|(_, token)| token.strong_count() > 0);
            if message.get("id").is_none() && message["method"].is_string() {
                if message["jsonrpc"] == "2.0" && message["method"] == "notifications/cancelled" {
                    let id = &message["params"]["requestId"];
                    for (key, token) in &pending {
                        if key == id
                            && let Some(flag) = token.upgrade()
                        {
                            flag.store(true, Ordering::Release);
                        }
                    }
                }
                continue;
            }
            // The server never sends requests, so a response cannot carry work.
            if message.get("method").is_none()
                && (message.get("result").is_some() || message.get("error").is_some())
            {
                continue;
            }
            let cancelled = Arc::new(AtomicBool::new(false));
            if let Some(id) = message.get("id").filter(|id| valid_id(id)) {
                pending.push((id.clone(), Arc::downgrade(&cancelled)));
            }
            Ok(Request { message, cancelled })
        } else {
            Err(failure(Value::Null, -32700, "parse error"))
        };
        if tx.send(frame).is_err() {
            break;
        }
    }
    Ok(())
}

pub(super) fn valid_id(id: &Value) -> bool {
    id.is_i64() || id.is_u64() || id.as_str().is_some_and(|s| s.len() <= 1024)
}

pub(super) fn run(mut handle: impl FnMut(&Value, &AtomicBool) -> Value) -> anyhow::Result<()> {
    let (tx, rx) = sync_channel(QUEUE);
    let reader = std::thread::spawn(move || read(io::stdin().lock(), tx));
    let mut out = io::stdout().lock();
    for frame in rx {
        let reply = match frame {
            Err(reply) => reply,
            Ok(request) => {
                if request.cancelled.load(Ordering::Acquire) {
                    continue;
                }
                let reply = handle(&request.message, &request.cancelled);
                if request.cancelled.load(Ordering::Acquire) {
                    continue;
                }
                reply
            }
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    reader
        .join()
        .map_err(|_| io::Error::other("MCP input stopped"))??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_is_scoped_to_outstanding_ids() {
        let input = br#"{"jsonrpc":"2.0","id":"1","method":"tools/list"}
{"jsonrpc":"2.0","id":1,"method":"tools/list"}
{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"1"}}
{"jsonrpc":"2.0","id":"1","method":"tools/list"}
"#;
        let (tx, rx) = sync_channel(QUEUE);
        read(&input[..], tx).unwrap();
        let cancelled = rx
            .into_iter()
            .map(|row| row.unwrap().cancelled.load(Ordering::Acquire))
            .collect::<Vec<_>>();
        assert_eq!(cancelled, [true, false, false]);
    }
}
