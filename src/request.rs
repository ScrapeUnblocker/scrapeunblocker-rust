//! Plumbing shared by every request builder: the query, the call, and how a
//! response body becomes the builder's output type.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::models::{
    CapturedPage, PageHeaders, PageResult, ParsedPage, ScreenshotFormat, ScreenshotImage,
};

/// The future a request builder turns into when awaited.
///
/// Boxed and `'static`, so it can be handed to `tokio::spawn`.
pub type ResponseFuture<T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'static>>;

/// Query parameters as the API names them. Setting a key again replaces it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Query(Vec<(String, String)>);

impl Query {
    pub(crate) fn new() -> Self {
        Query(Vec::new())
    }

    pub(crate) fn set(&mut self, key: &str, value: impl ToString) {
        self.0.retain(|(k, _)| k != key);
        self.0.push((key.to_owned(), value.to_string()));
    }

    /// Drop a parameter, so the API's default applies.
    pub(crate) fn remove(&mut self, key: &str) {
        self.0.retain(|(k, _)| k != key);
    }

    /// A repeated parameter: one `key=value` pair per item.
    pub(crate) fn set_each<T: ToString>(&mut self, key: &str, values: impl IntoIterator<Item = T>) {
        self.0.retain(|(k, _)| k != key);
        for value in values {
            self.0.push((key.to_owned(), value.to_string()));
        }
    }

    pub(crate) fn pairs(&self) -> &[(String, String)] {
        &self.0
    }
}

/// A list sent as one string, e.g. comma-separated keywords.
pub(crate) fn joined<S: Into<String>>(values: impl IntoIterator<Item = S>, sep: &str) -> String {
    values
        .into_iter()
        .map(Into::into)
        .collect::<Vec<_>>()
        .join(sep)
}

/// One API call: an endpoint path and its query.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    pub(crate) path: String,
    pub(crate) query: Query,
    /// The shortest time this call waits for its answer, even when the
    /// client's own timeout is lower (a screenshot call can take 90 s).
    pub(crate) min_timeout: Option<Duration>,
}

impl Call {
    pub(crate) fn new(path: impl Into<String>) -> Self {
        Call {
            path: path.into(),
            query: Query::new(),
            min_timeout: None,
        }
    }
}

/// An API response as a decoder sees it.
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Vec<u8>,
}

impl Answer {
    /// A response header as text, `None` when absent or not valid text.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    /// A response header parsed as a number, `None` when absent or not one.
    pub(crate) fn header_number<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.header(name)?.trim().parse().ok()
    }

    /// A sticky session call answered through another IP than the session's.
    pub(crate) fn session_changed(&self) -> bool {
        self.header("x-session-changed")
            .is_some_and(|v| v.trim() == "true")
    }
}

/// How a response becomes a builder's output.
pub(crate) trait Decode: Sized + Send + 'static {
    /// Decode a successful answer, or one [`delivered`](Decode::delivered)
    /// says is a result.
    fn decode(answer: Answer) -> Result<Self>;

    /// Whether an answer with an error status still carries this type's
    /// result rather than an error.
    fn delivered(answer: &Answer) -> bool {
        let _ = answer;
        false
    }
}

fn json(body: &[u8]) -> Result<Value> {
    serde_json::from_slice(body).map_err(|e| Error::Decode(format!("expected JSON: {e}")))
}

impl Decode for String {
    fn decode(answer: Answer) -> Result<Self> {
        Ok(String::from_utf8(answer.body)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }
}

impl Decode for Vec<u8> {
    fn decode(answer: Answer) -> Result<Self> {
        Ok(answer.body)
    }
}

impl Decode for Value {
    fn decode(answer: Answer) -> Result<Self> {
        json(&answer.body)
    }
}

impl Decode for ParsedPage {
    fn decode(answer: Answer) -> Result<Self> {
        let mut page = ParsedPage::from_value(json(&answer.body)?);
        page.session_changed = answer.session_changed();
        Ok(page)
    }
}

impl Decode for PageResult {
    fn decode(answer: Answer) -> Result<Self> {
        let mut page = PageResult::from_value(json(&answer.body)?);
        page.session_changed = answer.session_changed();
        Ok(page)
    }
}

impl Decode for CapturedPage {
    fn decode(answer: Answer) -> Result<Self> {
        let mut page = CapturedPage::from_value(json(&answer.body)?);
        page.session_changed = answer.session_changed();
        Ok(page)
    }
}

impl Decode for PageHeaders {
    fn decode(answer: Answer) -> Result<Self> {
        let mut page = PageHeaders::from_value(json(&answer.body)?);
        page.session_changed = answer.session_changed();
        Ok(page)
    }
}

impl Decode for ScreenshotImage {
    fn decode(answer: Answer) -> Result<Self> {
        let content_type = answer.header("content-type");
        let Some(format) = ScreenshotFormat::of_image(content_type, &answer.body) else {
            return Err(Error::Decode(format!(
                "expected a PNG or JPEG image, got Content-Type {:?} (an API host without \
                 screenshot support answers with the page's HTML)",
                content_type.unwrap_or("")
            )));
        };
        Ok(ScreenshotImage {
            content_type: content_type
                .filter(|ct| ct.trim().to_ascii_lowercase().starts_with("image/"))
                .map_or_else(|| format.content_type().to_owned(), str::to_owned),
            format,
            width: answer.header_number("x-screenshot-width"),
            height: answer.header_number("x-screenshot-height"),
            clipped: answer
                .header("x-screenshot-clipped")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("true")),
            origin_status: answer.header_number("x-origin-status"),
            session_changed: answer.session_changed(),
            bytes: answer.body,
        })
    }

    /// The target's own 404 or 410 page is photographed too (billed): the API
    /// answers with that status, `X-Origin-Status` and the image.
    fn delivered(answer: &Answer) -> bool {
        matches!(answer.status, 404 | 410)
            && answer.header("x-origin-status").is_some()
            && ScreenshotFormat::of_image(answer.header("content-type"), &answer.body).is_some()
    }
}

/// Makes a request builder runnable: `.await` (or `.send().await`) on the
/// async client, `.send()` on the blocking one.
macro_rules! executable {
    ($ty:ident -> $out:ty) => {
        impl ::std::future::IntoFuture for $ty<$crate::Client> {
            type Output = $crate::Result<$out>;
            type IntoFuture = $crate::ResponseFuture<$out>;

            fn into_future(self) -> Self::IntoFuture {
                Box::pin(async move { self.client.execute(self.call).await })
            }
        }

        impl $ty<$crate::Client> {
            /// Send the request. The same as awaiting the builder directly.
            pub fn send(self) -> $crate::ResponseFuture<$out> {
                ::std::future::IntoFuture::into_future(self)
            }
        }

        #[cfg(feature = "blocking")]
        impl $ty<$crate::blocking::Client> {
            /// Send the request and block until the answer arrives.
            pub fn send(self) -> $crate::Result<$out> {
                self.client.execute(self.call)
            }
        }
    };
}

pub(crate) use executable;
