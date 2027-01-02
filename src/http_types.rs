// SPDX-License-Identifier: Unlicense
//! Shared hyper 1 body types for REST, queue unix, and `splora-http`.

use std::convert::Infallible;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Empty, Full, LengthLimitError, Limited};
use hyper::StatusCode;
use hyper_util::rt::TokioTimer;

/// Cap for incoming request bodies (REST, queue unix, TLS front, HTTP/3).
pub const MAX_BODY_SIZE: usize = 1_000_000;
/// Bound on how long [`collect_request_body`] waits for the stream to finish.
pub const REQUEST_BODY_TIMEOUT: Duration = Duration::from_secs(30);

/// Boxed response body used by REST, queue unix, and the TLS front.
pub type HttpBody = http_body_util::combinators::BoxBody<Bytes, Infallible>;
/// Incoming request on hyper 1 servers.
pub type HttpRequest = hyper::Request<hyper::body::Incoming>;
/// Response with [`HttpBody`].
pub type HttpResponse = hyper::Response<HttpBody>;

/// Why [`collect_request_body`] stopped before returning bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectRequestBodyError {
    PayloadTooLarge,
    Body,
    Timeout,
}

pub fn full_body(data: impl Into<Bytes>) -> HttpBody {
    Full::new(data.into()).boxed()
}

pub fn empty_body() -> HttpBody {
    Empty::<Bytes>::new().boxed()
}

/// REST 413 body. Queue unix maps the same error to JSON.
pub fn payload_too_large_response() -> HttpResponse {
    hyper::Response::builder()
        .status(StatusCode::PAYLOAD_TOO_LARGE)
        .header("Content-Type", "text/plain")
        .body(full_body("Request body too large"))
        .unwrap_or_else(|_| hyper::Response::new(full_body("Request body too large")))
}

/// Collect a request body with a 1_000_000 byte cap and a 30 second wait.
///
/// `Content-Length` over the cap is HTTP 413 with no body poll. Otherwise
/// [`Limited`] stops the stream at the cap. A pending stream that never
/// finishes is [`CollectRequestBodyError::Timeout`].
pub async fn collect_request_body<B>(
    req: hyper::Request<B>,
) -> Result<Bytes, CollectRequestBodyError>
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    collect_request_body_with_timeout(req, REQUEST_BODY_TIMEOUT).await
}

/// Same collector as [`collect_request_body`] with a caller-chosen wait.
pub async fn collect_request_body_with_timeout<B>(
    req: hyper::Request<B>,
    body_timeout: Duration,
) -> Result<Bytes, CollectRequestBodyError>
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let oversize = req
        .headers()
        .get(hyper::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|n| n > MAX_BODY_SIZE as u64);
    if oversize {
        return Err(CollectRequestBodyError::PayloadTooLarge);
    }
    match tokio::time::timeout(
        body_timeout,
        Limited::new(req.into_body(), MAX_BODY_SIZE).collect(),
    )
    .await
    {
        Ok(Ok(collected)) => Ok(collected.to_bytes()),
        Ok(Err(e)) => {
            if e.downcast_ref::<LengthLimitError>().is_some() {
                Err(CollectRequestBodyError::PayloadTooLarge)
            } else {
                Err(CollectRequestBodyError::Body)
            }
        }
        Err(_) => Err(CollectRequestBodyError::Timeout),
    }
}

/// HTTP/1.1 builder with a Timer (required) and a header-read timeout.
/// Default in hyper 1 is 30 seconds when a timer is set. Callers pass 10 seconds.
pub fn http1_builder_with_header_read_timeout(
    timeout: Duration,
) -> hyper::server::conn::http1::Builder {
    let mut builder = hyper::server::conn::http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(timeout);
    builder
}

#[cfg(test)]
pub(crate) struct CountingBody {
    chunks: std::vec::IntoIter<Bytes>,
    polled: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
impl CountingBody {
    pub(crate) fn chunks(
        sizes: &[usize],
        polled: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    ) -> Self {
        let chunks = sizes
            .iter()
            .map(|&n| Bytes::from(vec![0u8; n]))
            .collect::<Vec<_>>()
            .into_iter();
        Self { chunks, polled }
    }
}

#[cfg(test)]
impl hyper::body::Body for CountingBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>> {
        use std::sync::atomic::Ordering;
        let this = self.get_mut();
        match this.chunks.next() {
            Some(chunk) => {
                this.polled.fetch_add(chunk.len(), Ordering::SeqCst);
                std::task::Poll::Ready(Some(Ok(hyper::body::Frame::data(chunk))))
            }
            None => std::task::Poll::Ready(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use http_body_util::BodyExt;

    /// Named contract: stream stops at 1_000_001 bytes and returns HTTP 413.
    /// A 413 after a full unbounded collect is still red.
    #[tokio::test]
    async fn collect_request_body_stops_at_max_and_returns_413() {
        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE, 1, 1024], Arc::clone(&polled));
        let req = hyper::Request::post("/").body(body).unwrap();
        let err = collect_request_body(req).await.unwrap_err();
        assert_eq!(err, CollectRequestBodyError::PayloadTooLarge);
        let resp = payload_too_large_response();
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let text = resp.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&text[..], b"Request body too large");
        let n = polled.load(Ordering::SeqCst);
        assert!(
            n <= MAX_BODY_SIZE + 1,
            "stream must stop at the cap, polled {n}"
        );
    }

    /// Named contract: a body of exactly 1_000_000 bytes is accepted.
    #[tokio::test]
    async fn collect_request_body_accepts_body_at_max_body_size() {
        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE], Arc::clone(&polled));
        let req = hyper::Request::post("/").body(body).unwrap();
        let bytes = collect_request_body(req)
            .await
            .expect("body at MAX_BODY_SIZE must be accepted");
        assert_eq!(bytes.len(), MAX_BODY_SIZE);
        assert_eq!(polled.load(Ordering::SeqCst), MAX_BODY_SIZE);
    }

    /// Named contract: Content-Length over the cap is 413 with zero bytes read.
    #[tokio::test]
    async fn collect_request_body_content_length_over_max_returns_413_before_buffering() {
        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[64], Arc::clone(&polled));
        let req = hyper::Request::post("/")
            .header("content-length", (MAX_BODY_SIZE as u64 + 1).to_string())
            .body(body)
            .unwrap();
        let err = collect_request_body(req).await.unwrap_err();
        assert_eq!(err, CollectRequestBodyError::PayloadTooLarge);
        assert_eq!(
            polled.load(Ordering::SeqCst),
            0,
            "must not read an advertised oversize body"
        );
    }

    struct PendingBody;

    impl hyper::body::Body for PendingBody {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>> {
            std::task::Poll::Pending
        }
    }

    /// Named contract: a body that never yields data returns Timeout.
    #[tokio::test]
    async fn collect_request_body_timeout_returns_timeout_error() {
        let req = hyper::Request::post("/").body(PendingBody).unwrap();
        let err = collect_request_body_with_timeout(req, Duration::from_millis(50))
            .await
            .unwrap_err();
        assert_eq!(err, CollectRequestBodyError::Timeout);
    }
}
