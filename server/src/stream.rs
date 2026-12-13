//! Big bodies, both ways, without holding them in memory: a request body a route reads a piece at a time on its
//! own thread (as Node's `pipeline(req, ...)`), and an answer streamed from a file (as `createReadStream`).

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Frame, Incoming};
use std::pin::Pin;
use std::task::{Context, Poll};

/// Every answer's body.
pub type Body = BoxBody<Bytes, std::io::Error>;

/// A whole answer.
pub fn full(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into())
        .map_err(|never| match never {})
        .boxed()
}

/// A file sent as it is, a piece at a time.
pub struct FileBody {
    file: tokio::fs::File,
    left: u64,
    buf: Vec<u8>,
}

impl FileBody {
    /// Sends `len` bytes of `file`.
    pub fn body(file: tokio::fs::File, len: u64) -> Body {
        FileBody {
            file,
            left: len,
            buf: vec![0; 256 * 1024],
        }
        .boxed()
    }
}

impl hyper::body::Body for FileBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, std::io::Error>>> {
        let me = self.get_mut();
        if me.left == 0 {
            return Poll::Ready(None);
        }
        let want = usize::try_from(me.left)
            .unwrap_or(usize::MAX)
            .min(me.buf.len());
        let mut rb = tokio::io::ReadBuf::new(me.buf.get_mut(..want).unwrap_or_default());
        match tokio::io::AsyncRead::poll_read(Pin::new(&mut me.file), cx, &mut rb) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(e)) => Poll::Ready(Some(Err(e))),
            Poll::Ready(Ok(())) => {
                let got = rb.filled().len();
                if got == 0 {
                    // the file is shorter than it said: stop (the connection ends short, as Node's stream would)
                    return Poll::Ready(Some(Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "file ended early",
                    ))));
                }
                me.left -= got as u64;
                Poll::Ready(Some(Ok(Frame::data(Bytes::copy_from_slice(rb.filled())))))
            }
        }
    }
}

/// A request body read as it comes, on the route's own thread (the route runs on the blocking pool).
pub struct BodyIn {
    rx: tokio::sync::mpsc::Receiver<Result<Bytes, ()>>,
    have: Bytes,
}

impl BodyIn {
    /// Starts passing `body` along as it arrives.
    pub fn pump(mut body: Incoming) -> BodyIn {
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tokio::spawn(async move {
            loop {
                match body.frame().await {
                    None => break,
                    Some(Ok(f)) => {
                        if let Ok(d) = f.into_data() {
                            if tx.send(Ok(d)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Some(Err(_)) => {
                        let _ = tx.send(Err(())).await;
                        break;
                    }
                }
            }
        });
        BodyIn {
            rx,
            have: Bytes::new(),
        }
    }
}

impl std::io::Read for BodyIn {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.have.is_empty() {
            match self.rx.blocking_recv() {
                None => return Ok(0),
                Some(Ok(b)) => self.have = b,
                Some(Err(())) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::ConnectionAborted,
                        "the request didn't arrive whole",
                    ))
                }
            }
        }
        let n = out.len().min(self.have.len());
        out.get_mut(..n)
            .unwrap_or_default()
            .copy_from_slice(self.have.get(..n).unwrap_or_default());
        self.have = self.have.slice(n..);
        Ok(n)
    }
}
