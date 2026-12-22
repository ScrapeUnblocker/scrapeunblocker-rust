# Changelog

Versions follow the other ScrapeUnblocker SDKs (Python, Node.js, Ruby, PHP), so
the same version number means the same API surface.

## 0.28.0 (2026-12-22)

- Removed `wish_search` and `wish_product`: Wish closed the wish.com store they read, so the API deactivated the plugin on 2026-12-22, and `/marketplace/wish-search` and `/marketplace/wish-product` now answer 410 Gone (not billed).

Breaking only for code that called these two methods; they no longer return data on any version.

## 0.27.1 (2026-12-20)

- `trustpilot_reviews` documentation: without a login Trustpilot shows 10 pages (200 reviews) of each filter combination. A `page` above 10 is answered with a `400` (not billed) that says how to reach more reviews - split the list by `stars`, `search` or `language` - and the response's `pagination.reachablePages` tells how many of `totalPages` can be fetched. Each page fetched is billed as one request (`pagesFetched`). No code changes.

No breaking changes.

## 0.27.0 (2026-12-09)

- `google_lens` takes two new setters. `.tab(name)` picks which Lens results come back: `"visual"`
  (default) - the visual matches, as before; `"exact"` - Lens's Exact matches: the pages that use
  this same image (any size or crop), returned in `exactMatches`, each with `title`, `url`,
  `domain`, `source`, `date` when Google shows one, the image's `width` and `height` on that page,
  `thumbnailUrl` and `position`, with `totalMatches` for how many the tab lists. An image no other
  page uses returns an empty `exactMatches`. `.full_urls(true)` (with `.tab("exact")`) waits up to
  about 40 seconds longer for the matches' real page URLs; without it, a match whose link has not
  come yet has a Google redirect link as its `url` and `domain` null. Billed the same. Both are only
  sent when set, so other requests are unchanged.

No breaking changes.

## 0.26.0 (2026-12-09)

- `serp` takes the new `.language(code)` setter: the language of the Google interface as a
  language code (`"de"`, `"fr"`, `"pt-BR"`, `"zh-TW"`, Google's `hl`); English when not set. Google
  ranks by it too, so `.language("de")` with `.proxy_country("de")` returns what a German user
  sees. The response has a new top-level `language` field with the language actually used. A value
  that is not a language code fails with `ApiErrorKind::Validation` (422). The parameter is only
  sent when set, so other requests are unchanged.
- The `serp` docs and README list the new first-page blocks the API returns: `shortVideos`,
  `images`, `discussions` (social posts and forum threads), `relatedWebsites`, `hotels` and
  `sponsoredProducts` (shopping ads, `url` is null), plus `views` on `videos`. Each is `[]` when
  Google shows none, and every block is read the same way whatever language the page is in.
  `.full_urls(true)` now also follows the links of video, short video, discussion and
  related-website cards to the real page.

No breaking changes.

## 0.25.0 (2026-12-08)

- `google_local` takes `.pages(n)` (1-10, default 1): how many result pages to fetch, about 20
  businesses each, merged into one `results` list without repeats. Each page that returned new
  businesses is billed as one request; `pagesFetched` in the response shows how many were. A search
  can run out of results before `pages`.

No breaking changes.

## 0.24.0 (2026-12-08)

- New `screenshot(url)` (async and blocking) for the API's `screenshot` parameter: an
  image of the page as the API's browser rendered it, after the page loads and after
  any `steps`. Returns a `ScreenshotImage` with `bytes`, `content_type`, `format`
  (`ScreenshotFormat::Png` or `Jpeg`), `width` and `height` (`X-Screenshot-Width` /
  `-Height`), `clipped` (a full page cut at 16,000 px), `origin_status`,
  `session_changed` and a `save(path)` helper; its `Debug` output shows the size, not
  the bytes. The builder takes `full_page` (whole page instead of the visible window),
  `format` (PNG by default; a PNG over 10 MB comes back as a JPEG), `proxy_country`,
  `steps` and `session`.
- A target's own 404 or 410 page is photographed and returned as a `ScreenshotImage`
  with `origin_status` set (billed), not as `ApiErrorKind::TargetNotFound`.
- New `ApiErrorKind::ScreenshotFailed` (HTTP 502): the page loaded, but its screenshot
  could not be taken. Not billed.
- A screenshot call waits at least 120 seconds for its answer, even when the client's
  timeout is lower (the API gives it up to 90 seconds).

No breaking changes.

## 0.23.0 (2026-12-08)

- Removed `shopee_search` and `shopee_product`: the API deactivated the Shopee plugin on 2026-12-08, and `/marketplace/shopee-search` and `/marketplace/shopee-product` now answer 410 Gone (not billed).

Breaking only for code that called these two methods; they no longer return data on any version.

## 0.22.0 (2026-11-23)

- Sticky sessions: `GetPageSource`, `GetMarkdown`, `ListElements`, `GetParsed`,
  `GetPageWithCookies`, `GetPageWithHeaders` and `GetPageWithXhr` (async and blocking)
  have a new `.session(id)` setter for the API's `session` parameter. Calls with the
  same id (1-64 letters, digits, `_`, `.`, `-`) leave through the same proxy IP while
  the session is in use (it expires after 10 minutes without calls). The parameter is
  only sent when set.
- `ParsedPage`, `PageResult`, `PageHeaders` and `CapturedPage` have a new
  `session_changed` field: `true` when the API answered with `X-Session-Changed: true`,
  i.e. the call was answered through another IP than the session's. `get_page_source`,
  `get_markdown` and `list_elements` still return a `String` / `Value`; use another
  builder when you need the flag.

No breaking changes.

## 0.21.0 (2026-11-23)

- New `get_page_with_headers(url)` (async and blocking) for the API's `get_headers`
  parameter: returns a `PageHeaders` with `html`, the target's own `status_code`,
  `final_url` after redirects, the target's response `headers` (lowercase names,
  `HeaderValues::One` or `HeaderValues::Many` - `set-cookie` is always a list),
  the `request_headers` actually sent, `proxy`, `cookies` (with `get_cookies(true)`)
  and `raw`. `PageHeaders::header(name)` looks a header up in any letter case. The
  builder takes `get_cookies`, `proxy_country` and `time_sleep`.

No breaking changes.

## 0.20.0 (2026-11-18)

- New `get_page_with_xhr(url, capture_xhr)` (async and blocking) for the API's `capture_xhr`
  parameter: the page is rendered in a real browser and every XHR/fetch response whose URL
  contains the fragment comes back as a `CapturedPage` (`html`, `xhr` - `XhrCall` with `url`,
  `method`, `status`, `content_type`, `body`, `body_omitted` and a `json()` helper -,
  `xhr_truncated`, `proxy`). The builder takes `proxy_country` and `steps`.
- `StepFailure::xhr` holds the responses the page received before a step failed, when the call
  used `capture_xhr`.

No breaking changes.

## 0.19.0

First release of the Rust client.

- Async `Client` (Tokio, reqwest) and a blocking client behind the `blocking` feature.
- `get_page_source`, `get_markdown`, `get_parsed`, `get_page_with_cookies`, `list_elements`,
  `serp` (with `full_urls`), `get_image`, browser `steps` via `Step`.
- Every public plugin as a method that returns a request builder (185 methods),
  plus `plugin(path)` for any endpoint by path.
- Typed errors: `Error::Api` with an `ApiErrorKind` for every status the API
  sends, target 404/410 details (`target_not_found`) and failed-step details
  (`step_failed`).
- Retries HTTP 429/502/503/504 and network errors with exponential backoff.
- `User-Agent: scrapeunblocker-rust/<version>`, plus your app's token via
  `ClientBuilder::user_agent`.
