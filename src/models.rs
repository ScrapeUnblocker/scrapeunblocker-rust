//! Return types for structured responses and the browser [`Step`] builder.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value};

/// Structured data extracted from a page, from [`Client::get_parsed`](crate::Client::get_parsed).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ParsedPage {
    /// What the API classified the page as, e.g. `"product"`.
    pub page_type: Option<String>,
    /// How the data was extracted (Schema.org, `__NEXT_DATA__`, AI rules).
    pub source: Option<String>,
    /// The extracted fields.
    pub data: Value,
    /// The full JSON payload as returned by the API.
    pub raw: Value,
    /// `false` when the page rendered but no structured data could be
    /// extracted from it (`data` is then empty). Billed like any delivered page.
    pub data_extracted: bool,
    /// The rendered page when `data_extracted` is `false`.
    pub html: Option<String>,
    /// The API's explanation when `data_extracted` is `false`.
    pub detail: Option<String>,
    /// `true` when the request named a sticky
    /// [`session`](crate::GetParsed::session) and the API answered it through
    /// another IP than the session's (the `X-Session-Changed` header).
    pub session_changed: bool,
}

impl ParsedPage {
    pub(crate) fn from_value(payload: Value) -> Self {
        let inner = match payload.get("data") {
            Some(v) if !v.is_null() => v.clone(),
            Some(_) => Value::Object(Map::new()),
            None => payload.clone(),
        };
        let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
        ParsedPage {
            page_type: text(&inner, "page_type"),
            source: text(&inner, "source"),
            data: inner.get("data").cloned().unwrap_or(Value::Null),
            data_extracted: payload.get("data_extracted") != Some(&Value::Bool(false)),
            html: text(&payload, "html"),
            detail: text(&payload, "detail"),
            raw: payload,
            session_changed: false,
        }
    }
}

/// A page plus the cookies and proxy that served it, from
/// [`Client::get_page_with_cookies`](crate::Client::get_page_with_cookies).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PageResult {
    /// The rendered HTML.
    pub html: Option<String>,
    /// The cookies set during the visit, as the API returned them.
    pub cookies: Value,
    /// The proxy (country) the page was fetched through.
    pub proxy: Option<String>,
    /// The full JSON payload as returned by the API.
    pub raw: Value,
    /// `true` when the request named a sticky
    /// [`session`](crate::GetPageWithCookies::session) and the API answered it through
    /// another IP than the session's (the `X-Session-Changed` header).
    pub session_changed: bool,
}

impl PageResult {
    pub(crate) fn from_value(payload: Value) -> Self {
        let first = |keys: &[&str]| {
            keys.iter()
                .filter_map(|k| payload.get(*k).and_then(Value::as_str))
                .find(|s| !s.is_empty())
                .map(str::to_owned)
        };
        PageResult {
            html: first(&["html", "page_source", "content"]),
            cookies: payload.get("cookies").cloned().unwrap_or(Value::Null),
            proxy: first(&["proxy", "proxy_address"]),
            raw: payload,
            session_changed: false,
        }
    }
}

/// The value of one response header in [`PageHeaders::headers`].
///
/// A header the target sent more than once comes back joined with `", "` as
/// one string, except `set-cookie`, which is always a list (a cookie's
/// `Expires` date has a comma of its own, so joining would break it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderValues {
    /// One string: a header sent once, or repeats joined with `", "`.
    One(String),
    /// Every value on its own (`set-cookie`).
    Many(Vec<String>),
}

impl HeaderValues {
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::String(s) => Some(HeaderValues::One(s.clone())),
            Value::Array(items) => Some(HeaderValues::Many(
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            )),
            _ => None,
        }
    }

    /// The value as one string; `None` for a list.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            HeaderValues::One(s) => Some(s),
            HeaderValues::Many(_) => None,
        }
    }

    /// Every value: one item for a single string, each item of a list.
    pub fn values(&self) -> &[String] {
        match self {
            HeaderValues::One(s) => std::slice::from_ref(s),
            HeaderValues::Many(items) => items,
        }
    }
}

/// A page plus the target's own status, final URL and headers, from
/// [`Client::get_page_with_headers`](crate::Client::get_page_with_headers).
///
/// Each field the render path could not observe is `None`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PageHeaders {
    /// The rendered page.
    pub html: Option<String>,
    /// The status the target answered with, e.g. `200`, or `401` for a
    /// target's own refusal page.
    pub status_code: Option<u16>,
    /// The URL the target answered for, after redirects.
    pub final_url: Option<String>,
    /// The target's response headers. Names are lowercase; see [`HeaderValues`].
    pub headers: Option<BTreeMap<String, HeaderValues>>,
    /// The headers actually sent to the target. Names are lowercase.
    pub request_headers: Option<BTreeMap<String, String>>,
    /// Country of the exit that served the request (lowercase ISO-2).
    pub proxy: Option<String>,
    /// The cookies set during the visit, as the API returned them; `None`
    /// unless the request asked for them with
    /// [`get_cookies`](crate::GetPageWithHeaders::get_cookies).
    pub cookies: Option<Value>,
    /// The full JSON payload as returned by the API.
    pub raw: Value,
    /// `true` when the request named a sticky
    /// [`session`](crate::GetPageWithHeaders::session) and the API answered it through
    /// another IP than the session's (the `X-Session-Changed` header).
    pub session_changed: bool,
}

impl PageHeaders {
    pub(crate) fn from_value(payload: Value) -> Self {
        let text = |key: &str| payload.get(key).and_then(Value::as_str).map(str::to_owned);
        let object = |key: &str| payload.get(key).and_then(Value::as_object);
        PageHeaders {
            html: text("html"),
            status_code: payload
                .get("status_code")
                .and_then(Value::as_u64)
                .and_then(|s| u16::try_from(s).ok()),
            final_url: text("final_url"),
            headers: object("headers").map(|map| {
                map.iter()
                    .filter_map(|(k, v)| Some((k.clone(), HeaderValues::from_value(v)?)))
                    .collect()
            }),
            request_headers: object("request_headers").map(|map| {
                map.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            }),
            proxy: text("proxy"),
            cookies: payload.get("cookies").filter(|v| !v.is_null()).cloned(),
            raw: payload,
            session_changed: false,
        }
    }

    /// A response header by name, in any letter case.
    pub fn header(&self, name: &str) -> Option<&HeaderValues> {
        self.headers.as_ref()?.get(&name.to_ascii_lowercase())
    }
}

/// One XHR/fetch response the page received, from
/// [`Client::get_page_with_xhr`](crate::Client::get_page_with_xhr).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct XhrCall {
    /// The URL the page requested.
    pub url: String,
    /// The HTTP method, e.g. `"GET"`.
    pub method: String,
    /// The status the site answered; `0` when the request failed without a response.
    pub status: u16,
    /// The response's `Content-Type`.
    pub content_type: Option<String>,
    /// The response body as text; `None` when it was not returned (see `body_omitted`).
    pub body: Option<String>,
    /// Why `body` is `None`: `"binary"`, `"size_limit"`, `"in_flight"`,
    /// `"redirect"`, `"unavailable"` or `"request_failed"`.
    pub body_omitted: Option<String>,
}

impl XhrCall {
    pub(crate) fn from_value(item: &Value) -> Self {
        let text = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_owned);
        XhrCall {
            url: text("url").unwrap_or_default(),
            method: text("method").unwrap_or_else(|| "GET".to_owned()),
            status: item
                .get("status")
                .and_then(Value::as_u64)
                .and_then(|s| u16::try_from(s).ok())
                .unwrap_or(0),
            content_type: text("content_type"),
            body: text("body"),
            body_omitted: text("body_omitted"),
        }
    }

    /// The body parsed as JSON. Fails when there is no body or it is not JSON.
    pub fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_str(self.body.as_deref().unwrap_or(""))
    }
}

/// A page plus the XHR/fetch responses it received, from
/// [`Client::get_page_with_xhr`](crate::Client::get_page_with_xhr).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CapturedPage {
    /// The rendered page.
    pub html: Option<String>,
    /// The matching responses in the order the page received them.
    pub xhr: Vec<XhrCall>,
    /// `true` when more responses matched than were returned.
    pub xhr_truncated: bool,
    /// Country of the exit that served the request.
    pub proxy: Option<String>,
    /// The full JSON payload as returned by the API.
    pub raw: Value,
    /// `true` when the request named a sticky
    /// [`session`](crate::GetPageWithXhr::session) and the API answered it through
    /// another IP than the session's (the `X-Session-Changed` header).
    pub session_changed: bool,
}

impl CapturedPage {
    pub(crate) fn from_value(payload: Value) -> Self {
        CapturedPage {
            html: payload
                .get("html")
                .and_then(Value::as_str)
                .map(str::to_owned),
            xhr: xhr_calls(payload.get("xhr")).unwrap_or_default(),
            xhr_truncated: payload.get("xhr_truncated") == Some(&Value::Bool(true)),
            proxy: payload
                .get("proxy")
                .and_then(Value::as_str)
                .map(str::to_owned),
            raw: payload,
            session_changed: false,
        }
    }
}

/// The `xhr` array of a response, or `None` when it is absent.
pub(crate) fn xhr_calls(value: Option<&Value>) -> Option<Vec<XhrCall>> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().map(XhrCall::from_value).collect())
}

/// The image format of a screenshot, for
/// [`Screenshot::format`](crate::Screenshot::format) and
/// [`ScreenshotImage::format`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScreenshotFormat {
    /// PNG: lossless (the default).
    #[default]
    Png,
    /// JPEG: a smaller file.
    Jpeg,
}

impl ScreenshotFormat {
    /// The value the API takes, `"png"` or `"jpeg"`.
    pub fn as_str(self) -> &'static str {
        match self {
            ScreenshotFormat::Png => "png",
            ScreenshotFormat::Jpeg => "jpeg",
        }
    }

    /// The usual file extension, `"png"` or `"jpg"`.
    pub fn extension(self) -> &'static str {
        match self {
            ScreenshotFormat::Png => "png",
            ScreenshotFormat::Jpeg => "jpg",
        }
    }

    pub(crate) fn content_type(self) -> &'static str {
        match self {
            ScreenshotFormat::Png => "image/png",
            ScreenshotFormat::Jpeg => "image/jpeg",
        }
    }

    /// The format of an image answer: by its `Content-Type`, else by the
    /// bytes' signature. `None` when the answer is no PNG or JPEG.
    pub(crate) fn of_image(content_type: Option<&str>, body: &[u8]) -> Option<Self> {
        let media = content_type
            .and_then(|ct| ct.split(';').next())
            .map(|ct| ct.trim().to_ascii_lowercase())
            .unwrap_or_default();
        match media.as_str() {
            "image/png" => Some(ScreenshotFormat::Png),
            "image/jpeg" | "image/jpg" => Some(ScreenshotFormat::Jpeg),
            _ if body.starts_with(b"\x89PNG\r\n\x1a\n") => Some(ScreenshotFormat::Png),
            _ if body.starts_with(&[0xFF, 0xD8, 0xFF]) => Some(ScreenshotFormat::Jpeg),
            _ => None,
        }
    }
}

impl fmt::Display for ScreenshotFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An image of the rendered page, from
/// [`Client::screenshot`](crate::Client::screenshot).
///
/// Its `Debug` output shows the image's size, not its bytes.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ScreenshotImage {
    /// The image file as the API sent it.
    pub bytes: Vec<u8>,
    /// The response's `Content-Type`, `"image/png"` or `"image/jpeg"`.
    pub content_type: String,
    /// The image's format. A PNG over 10 MB comes back as a JPEG, so this can
    /// differ from the format asked for.
    pub format: ScreenshotFormat,
    /// Width in pixels (`X-Screenshot-Width`), when the API sent it.
    pub width: Option<u32>,
    /// Height in pixels (`X-Screenshot-Height`), when the API sent it.
    pub height: Option<u32>,
    /// `true` when a [`full_page`](crate::Screenshot::full_page) screenshot
    /// was cut at 16,000 px because the page went on below
    /// (`X-Screenshot-Clipped`).
    pub clipped: bool,
    /// The status the target answered with, when the API reported it
    /// (`X-Origin-Status`): `Some(404)` or `Some(410)` when the image shows
    /// the target's own not-found page (billed).
    pub origin_status: Option<u16>,
    /// `true` when the request named a sticky
    /// [`session`](crate::Screenshot::session) and the API answered it through
    /// another IP than the session's (the `X-Session-Changed` header).
    pub session_changed: bool,
}

impl ScreenshotImage {
    /// Write the image to a file, e.g. `"page.png"`; see
    /// [`ScreenshotFormat::extension`] for the extension that matches
    /// [`format`](Self::format).
    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, &self.bytes)
    }
}

impl fmt::Debug for ScreenshotImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScreenshotImage")
            .field("bytes", &format_args!("<{} bytes>", self.bytes.len()))
            .field("content_type", &self.content_type)
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("clipped", &self.clipped)
            .field("origin_status", &self.origin_status)
            .field("session_changed", &self.session_changed)
            .finish()
    }
}

/// One browser action for the `steps` option of
/// [`Client::get_page_source`](crate::Client::get_page_source) and
/// [`Client::get_markdown`](crate::Client::get_markdown).
///
/// Steps run in order in a real browser after the page loads; the API runs a
/// request with steps once. If a step fails the call returns
/// [`ApiErrorKind::StepFailed`](crate::ApiErrorKind::StepFailed) with the step's
/// index, action, reason and the page HTML at that moment.
///
/// ```
/// use scrapeunblocker::Step;
///
/// let steps = [
///     Step::type_text("input[name=q]", "wireless headphones"),
///     Step::press_key("Enter"),
///     Step::wait_for(".search-results").timeout_ms(10_000),
/// ];
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Step(Map<String, Value>);

impl Step {
    fn new(action: &str) -> Self {
        let mut map = Map::new();
        map.insert("action".into(), action.into());
        Step(map)
    }

    fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.0.insert(key.into(), value.into());
        self
    }

    /// Wait until an element matching `selector` appears.
    pub fn wait_for(selector: impl Into<String>) -> Self {
        Self::new("wait_for").with("selector", selector.into())
    }

    /// Wait until `text` appears anywhere on the page.
    pub fn wait_for_text(text: impl Into<String>) -> Self {
        Self::new("wait_for_text").with("value", text.into())
    }

    /// Wait a fixed number of milliseconds.
    pub fn wait(ms: u64) -> Self {
        Self::new("wait").with("value", ms)
    }

    /// Click the element matching `selector`.
    pub fn click(selector: impl Into<String>) -> Self {
        Self::new("click").with("selector", selector.into())
    }

    /// Type `value` into the field matching `selector` (the `type` action).
    pub fn type_text(selector: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new("type")
            .with("selector", selector.into())
            .with("value", value.into())
    }

    /// Choose the option `value` in the `<select>` matching `selector`.
    pub fn select(selector: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new("select")
            .with("selector", selector.into())
            .with("value", value.into())
    }

    /// Press a key: `Enter`, `Tab`, `Escape`, `Backspace`, `Delete`, `Space`,
    /// `ArrowUp`/`Down`/`Left`/`Right`, `Home`, `End`, `PageUp` or `PageDown`.
    pub fn press_key(key: impl Into<String>) -> Self {
        Self::new("press_key").with("value", key.into())
    }

    /// Scroll to the bottom of the page.
    pub fn scroll_to_bottom() -> Self {
        Self::new("scroll").with("value", "bottom")
    }

    /// Scroll by a number of pixels (negative scrolls up).
    pub fn scroll_by(pixels: i64) -> Self {
        Self::new("scroll").with("value", pixels)
    }

    /// How `selector` is read: `css` (the default), `xPath`, `className` or `tagName`.
    pub fn selector_type(self, selector_type: impl Into<String>) -> Self {
        self.with("selector_type", selector_type.into())
    }

    /// How long this step may wait, in milliseconds.
    pub fn timeout_ms(self, ms: u64) -> Self {
        self.with("timeout_ms", ms)
    }

    /// For [`Step::type_text`]: clear the field before typing.
    pub fn clear(self, clear: bool) -> Self {
        self.with("clear", clear)
    }

    /// A step given as raw JSON, for an action this version has no helper for.
    /// Returns `None` when `value` is not a JSON object.
    pub fn from_json(value: Value) -> Option<Self> {
        match value {
            Value::Object(map) => Some(Step(map)),
            _ => None,
        }
    }
}
