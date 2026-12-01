//! JSON request body extractor.
//!
//! Since 0.8, axum's `Json` refuses a body with data after the JSON document. Earlier versions read
//! the first JSON value and ignored the rest. `JsonBody` keeps that behaviour so existing API
//! clients get the same answers; every other case (content type, syntax and data errors, body
//! limit) is handled by axum's `Json` and gives the same rejection.

use axum::body::{Body, Bytes};
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::Json;
use serde::de::{DeserializeOwned, IgnoredAny};

pub(super) struct JsonBody<T>(pub(super) T);

impl<T, S> FromRequest<S> for JsonBody<T>
where
	T: DeserializeOwned,
	S: Send + Sync,
{
	type Rejection = JsonRejection;

	async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
		let (parts, body) = req.into_parts();
		// The content type is checked before the body is read, as axum does.
		let headers_only = Request::from_parts(parts.clone(), Body::empty());
		if let Err(e @ JsonRejection::MissingJsonContentType(_)) = Json::<IgnoredAny>::from_request(headers_only, state).await {
			return Err(e);
		}
		let bytes = Bytes::from_request(Request::from_parts(parts, body), state).await?;
		let Json(value) = Json::<T>::from_bytes(&bytes[..first_value_len(&bytes)])?;
		Ok(Self(value))
	}
}

/// Length of the leading bytes that hold the first JSON value, or the whole input when it does not
/// start with a valid value (the error is then reported on the full body).
fn first_value_len(bytes: &[u8]) -> usize {
	let mut values = serde_json::Deserializer::from_slice(bytes).into_iter::<IgnoredAny>();
	match values.next() {
		Some(Ok(_)) => values.byte_offset(),
		_ => bytes.len(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use axum::http::{header, StatusCode};
	use axum::response::IntoResponse;
	use serde::Deserialize;

	#[derive(Deserialize, Debug, PartialEq)]
	struct Named {
		name: String,
	}

	async fn extract(content_type: Option<&str>, body: &'static str) -> Result<Named, (StatusCode, String)> {
		let mut req = Request::builder().method("POST").uri("/");
		if let Some(ct) = content_type {
			req = req.header(header::CONTENT_TYPE, ct);
		}
		let req = req.body(Body::from(body)).unwrap();
		match JsonBody::<Named>::from_request(req, &()).await {
			Ok(JsonBody(v)) => Ok(v),
			Err(e) => {
				let res = e.into_response();
				let status = res.status();
				let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
				Err((status, String::from_utf8(bytes.to_vec()).unwrap()))
			}
		}
	}

	async fn axum_json(content_type: Option<&str>, body: &'static str) -> (StatusCode, String) {
		let mut req = Request::builder().method("POST").uri("/");
		if let Some(ct) = content_type {
			req = req.header(header::CONTENT_TYPE, ct);
		}
		let req = req.body(Body::from(body)).unwrap();
		let res = Json::<Named>::from_request(req, &()).await.err().unwrap().into_response();
		let status = res.status();
		let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
		(status, String::from_utf8(bytes.to_vec()).unwrap())
	}

	#[tokio::test]
	async fn data_after_the_first_value_is_ignored() {
		let json = Some("application/json");
		let named = || Named { name: "Encore".into() };
		assert_eq!(extract(json, r#"{"name":"Encore"}"#).await, Ok(named()));
		assert_eq!(extract(json, "{\"name\":\"Encore\"} x").await, Ok(named()));
		assert_eq!(extract(json, "{\"name\":\"Encore\"}{\"name\":\"Autre\"}").await, Ok(named()));
		assert_eq!(extract(json, " {\"name\":\"Encore\"}\n").await, Ok(named()));
		assert_eq!(extract(Some("application/json; charset=utf-8"), "{\"name\":\"Encore\"}]").await, Ok(named()));
	}

	#[tokio::test]
	async fn other_errors_match_axum() {
		let json = Some("application/json");
		let cases: [(Option<&str>, &'static str); 9] = [
			(None, r#"{"name":"Encore"}"#),
			(Some("text/plain"), r#"{"name":"Encore"}"#),
			(json, ""),
			(json, "  "),
			(json, "{\"name\":"),
			(json, "{\"name\" 1} x"),
			(json, r#"{"name":5}"#),
			(json, "{} x"),
			(json, "12x"),
		];
		for (ct, body) in cases {
			assert_eq!(extract(ct, body).await.err().unwrap(), axum_json(ct, body).await, "{:?} {:?}", ct, body);
		}
	}
}
