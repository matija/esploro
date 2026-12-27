use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use http_body::{Body, Frame, SizeHint};
use hyper::body::{Buf, Bytes};

pub(super) struct Full {
    data: Option<Vec<u8>>,
}

impl Full {
    pub(super) fn new(data: impl Into<Vec<u8>>) -> Self {
        Self {
            data: Some(data.into()),
        }
    }
}

impl Body for Full {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Poll::Ready(
            self.data
                .take()
                .map(|data| Ok(Frame::data(Bytes::from(data)))),
        )
    }

    fn is_end_stream(&self) -> bool {
        self.data.is_none()
    }

    fn size_hint(&self) -> SizeHint {
        let mut hint = SizeHint::new();
        if let Some(data) = &self.data {
            hint.set_exact(data.len() as u64);
        }
        hint
    }
}

#[derive(Debug)]
pub(super) enum CollectError {
    LengthLimit,
    Body(Box<dyn std::error::Error + Send + Sync>),
}

pub(super) async fn collect_limited<B: Body>(body: B, limit: usize) -> Result<Vec<u8>, CollectError>
where
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let mut body = std::pin::pin!(body);
    let mut output = Vec::new();
    let mut remaining = limit;
    loop {
        let frame = std::future::poll_fn(|cx| body.as_mut().poll_frame(cx)).await;
        match frame {
            None => return Ok(output),
            Some(Err(error)) => return Err(CollectError::Body(error.into())),
            Some(Ok(frame)) => {
                let Ok(mut data) = frame.into_data() else {
                    continue;
                };
                let length = data.remaining();
                if length > remaining {
                    return Err(CollectError::LengthLimit);
                }
                remaining -= length;
                let bytes = data.copy_to_bytes(length);
                output.extend_from_slice(&bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn full_reports_exact_size_and_ends() {
        let mut body = std::pin::pin!(Full::new(b"abc".as_slice()));
        assert_eq!(body.size_hint().exact(), Some(3));
        assert!(!body.is_end_stream());
        let frame = std::future::poll_fn(|cx| body.as_mut().poll_frame(cx))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(frame.into_data().unwrap(), "abc");
        assert!(body.is_end_stream());
        assert!(std::future::poll_fn(|cx| body.as_mut().poll_frame(cx))
            .await
            .is_none());
    }

    #[tokio::test]
    async fn collect_enforces_limit() {
        assert_eq!(
            collect_limited(Full::new(b"abcd".as_slice()), 4)
                .await
                .unwrap(),
            b"abcd"
        );
        assert!(matches!(
            collect_limited(Full::new(b"abcde".as_slice()), 4).await,
            Err(CollectError::LengthLimit)
        ));
    }
}
