//! Reads the list of songs and the songs themselves from GitHub, for `breezetake_pipeline::songs`, which says what may
//! be read and checks what arrives.
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use breezetake_pipeline::Result;
use breezetake_pipeline::engine::CANCELLED;

/// A connection that says nothing for this long is a broken one.
const SILENT: Duration = Duration::from_secs(20);

/// The window as it is developed may get its songs elsewhere, from a server that has the same files. The app that people
/// get has no such setting.
#[cfg(not(feature = "engine"))]
fn place(url: &str) -> (String, bool) {
    match std::env::var("BREEZETAKE_SONGS").ok().filter(|base| !base.is_empty()) {
        Some(base) => (format!("{base}/{}", url.rsplit('/').next().unwrap_or_default()), false),
        None => (url.to_owned(), true),
    }
}

#[cfg(feature = "engine")]
fn place(url: &str) -> (String, bool) {
    (url.to_owned(), true)
}

fn client(https_only: bool) -> std::result::Result<reqwest::Client, reqwest::Error> {
    // As the updater does: whoever is first says how connections are encrypted.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    // Also where GitHub sends the download on to.
    let client = reqwest::Client::builder().https_only(https_only).user_agent("Breezetake");
    client.connect_timeout(Duration::from_secs(15)).read_timeout(SILENT).build()
}

/// The whole chain of what went wrong, for the log.
fn why(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(error) = next {
        text = format!("{text}: {error}");
        next = error.source();
    }
    text
}

/// Gives what is at `url` to `take`, piece by piece. The request runs beside this thread, so `stop` works at once.
/// Not for a thread of the async runtime: it would wait here for a task that is next in its own line.
pub fn get(url: &str, stop: &AtomicBool, take: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let (url, https_only) = place(url);
    let (send, pieces) = sync_channel::<Result<Vec<u8>>>(16);
    let task = tauri::async_runtime::spawn(async move {
        let went = async {
            // Who never answers is out of reach. An answer that breaks off is one bad download.
            let offline = |error: reqwest::Error| format!("OFFLINE: {}", why(&error));
            let mut answer = client(https_only).map_err(|e| why(&e))?.get(url).send().await.map_err(offline)?;
            if !answer.status().is_success() {
                return Err(format!("REFUSED: {}", answer.status()));
            }
            while let Some(piece) = answer.chunk().await.map_err(|error| format!("BROKEN: {}", why(&error)))? {
                let _ = send.send(Ok(piece.to_vec()));
            }
            Ok(())
        };
        let went = went.await;
        if let Err(error) = went {
            let _ = send.send(Err(error));
        }
    });
    let mut heard = Instant::now();
    let went = loop {
        if stop.load(Ordering::Relaxed) {
            break Err(CANCELLED.into());
        }
        match pieces.recv_timeout(Duration::from_millis(80)) {
            Ok(piece) => {
                heard = Instant::now();
                if let Err(error) = piece.and_then(|piece| take(&piece)) {
                    break Err(error);
                }
            }
            // The other end is gone: everything has arrived.
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
            Err(RecvTimeoutError::Timeout) if heard.elapsed() > SILENT * 2 => {
                break Err("OFFLINE: nobody answers".into());
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    task.abort();
    went
}
