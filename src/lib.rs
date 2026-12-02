//! [TOON](https://toonformat.dev/) for [Laravel for Rust](https://laravel.com/rust): a compact,
//! line-oriented encoding of JSON that cuts the tokens a model reads by about half.
//!
//! Encode anything that implements [`Serialize`], such as a model, a page of results or a
//! `serde_json::Value`, and decode TOON back:
//!
//! ```
//! use serde_json::json;
//!
//! let data = json!({
//!     "users": [
//!         { "id": 1, "name": "Alice", "active": true },
//!         { "id": 2, "name": "Bob", "active": false },
//!     ],
//! });
//!
//! let toon = laravel_toon::encode(&data)?;
//! assert_eq!(toon, "users[2]{id,name,active}:\n  1,Alice,true\n  2,Bob,false");
//!
//! assert_eq!(laravel_toon::decode(&toon)?, data);
//! # Ok::<(), laravel_toon::Error>(())
//! ```
//!
//! Inside the application, [`encode`], [`decode`] and [`ToToon::to_toon`] use the
//! application's [`ToonConfig`], set by [`ToonServiceProvider`]. Outside it, they use the
//! defaults. [`Toon`] encodes with a config of your own, and [`ToonResponse`] returns TOON from a
//! handler.
//!
//! The encoder and decoder implement the [TOON v4.1 specification](https://github.com/toon-format/spec/blob/main/SPEC.md)
//! and pass its official test suite.

mod config;
mod decoder;
mod encoder;
mod error;

use laravel::config::{Config, Env};
use laravel::context::Context;
use laravel::foundation::ServiceProvider;
use laravel::http::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

pub use crate::config::{Delimiter, Omit, ToonConfig};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
pub use crate::error::Error;

/// A `Result` whose error is a TOON [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The deepest nesting the decoder accepts, counting indentation levels and nested field groups.
/// Deeper documents error with [`Error::TooDeep`], so a hostile document can't exhaust the stack.
pub const MAX_DEPTH: usize = 256;

/// The provisional media type of TOON documents.
pub const CONTENT_TYPE_TOON: &str = "text/toon; charset=utf-8";

/// Encodes and decodes TOON with one [`ToonConfig`].
///
/// ```
/// use laravel_toon::{Delimiter, Toon, ToonConfig};
///
/// let toon = Toon::new(ToonConfig { delimiter: Delimiter::Pipe, ..ToonConfig::default() });
///
/// assert_eq!(toon.encode(&["a", "b"])?, "[2|]: a|b");
/// # Ok::<(), laravel_toon::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Toon {
    config: ToonConfig,
}

impl Toon {
    /// A TOON encoder and decoder with the given config.
    #[must_use]
    pub fn new(config: ToonConfig) -> Self {
        Self { config }
    }

    /// The config this encoder and decoder use.
    #[must_use]
    pub fn config(&self) -> &ToonConfig {
        &self.config
    }

    /// Encodes a value as a TOON document.
    ///
    /// # Errors
    ///
    /// Errors when the value can't be serialized to JSON, such as a map with non-string keys, or
    /// when the config is invalid.
    pub fn encode<T: Serialize + ?Sized>(&self, value: &T) -> Result<String> {
        self.config.validate()?;

        Ok(encoder::Encoder::new(&self.config).encode(&serde_json::to_value(value)?))
    }

    /// Decodes a TOON document into a JSON value.
    ///
    /// # Errors
    ///
    /// Errors when the document is malformed. In strict mode, it also errors on length and
    /// width mismatches, duplicate keys and indentation errors. It also errors when the config is
    /// invalid.
    pub fn decode(&self, toon: &str) -> Result<Value> {
        self.config.validate()?;
        decoder::Decoder::decode(&self.config, toon)
    }

    /// Decodes a TOON document into a type of your own.
    ///
    /// # Errors
    ///
    /// Errors when the document is malformed or doesn't fit `T`.
    pub fn decode_as<T: DeserializeOwned>(&self, toon: &str) -> Result<T> {
        Ok(serde_json::from_value(self.decode(toon)?)?)
    }

    /// Compares the length of a value's JSON and TOON encodings.
    ///
    /// # Errors
    ///
    /// Errors when the value can't be serialized to JSON.
    pub fn diff<T: Serialize + ?Sized>(&self, value: &T) -> Result<Diff> {
        let json_chars = serde_json::to_string(value)?.len();
        let toon_chars = self.encode(value)?.len();
        let savings_percent = if json_chars == 0 {
            0.0
        } else {
            // Exact for any document under 2^52 bytes.
            #[allow(clippy::cast_precision_loss)]
            let ratio = toon_chars as f64 / json_chars as f64;
            ((1.0 - ratio) * 1000.0).round() / 10.0
        };

        Ok(Diff {
            json_chars,
            toon_chars,
            saved_chars: i64::try_from(json_chars).unwrap_or(i64::MAX)
                - i64::try_from(toon_chars).unwrap_or(i64::MAX),
            savings_percent,
        })
    }

    /// Encodes only the given keys of an object, or of each object in a list, in the order the
    /// keys are given.
    ///
    /// # Errors
    ///
    /// Errors when the value can't be serialized to JSON.
    pub fn only<T: Serialize + ?Sized>(&self, value: &T, keys: &[&str]) -> Result<String> {
        self.encode(&filter_keys(serde_json::to_value(value)?, keys))
    }
}

/// How much shorter a value's TOON encoding is than its JSON encoding, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Diff {
    /// The length of the JSON encoding.
    pub json_chars: usize,
    /// The length of the TOON encoding.
    pub toon_chars: usize,
    /// How much shorter the TOON encoding is; negative when it's longer.
    pub saved_chars: i64,
    /// The saving as a percentage of the JSON length, to one decimal.
    pub savings_percent: f64,
}

fn filter_keys(value: Value, keys: &[&str]) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| filter_keys(item, keys))
                .collect(),
        ),
        Value::Object(mut object) => Value::Object(
            keys.iter()
                .filter_map(|key| object.remove(*key).map(|value| (key.to_string(), value)))
                .collect::<Map<_, _>>(),
        ),
        value => value,
    }
}

/// A [`Toon`] with the application's config, or the defaults outside the application.
fn app_toon() -> Toon {
    let config = Context::current().map(|_| laravel::config());

    Toon::new(
        config
            .as_deref()
            .and_then(Config::get::<ToonConfig>)
            .cloned()
            .unwrap_or_default(),
    )
}

/// Encodes a value with the application's config.
///
/// # Errors
///
/// Errors when the value can't be serialized to JSON.
pub fn encode<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    app_toon().encode(value)
}

/// Decodes a TOON document with the application's config.
///
/// # Errors
///
/// Errors when the document is malformed.
pub fn decode(toon: &str) -> Result<Value> {
    app_toon().decode(toon)
}

/// Decodes a TOON document into a type of your own, with the application's config.
///
/// # Errors
///
/// Errors when the document is malformed or doesn't fit `T`.
pub fn decode_as<T: DeserializeOwned>(toon: &str) -> Result<T> {
    app_toon().decode_as(toon)
}

/// Compares a value's JSON and TOON lengths, with the application's config.
///
/// # Errors
///
/// Errors when the value can't be serialized to JSON.
pub fn diff<T: Serialize + ?Sized>(value: &T) -> Result<Diff> {
    app_toon().diff(value)
}

/// Encodes only the given keys, with the application's config. See [`Toon::only`].
///
/// # Errors
///
/// Errors when the value can't be serialized to JSON.
pub fn only<T: Serialize + ?Sized>(value: &T, keys: &[&str]) -> Result<String> {
    app_toon().only(value, keys)
}

/// Adds `to_toon` to every serializable value, such as models, collections and pages.
///
/// ```
/// use laravel_toon::ToToon;
///
/// assert_eq!(vec![1, 2, 3].to_toon()?, "[3]: 1,2,3");
/// # Ok::<(), laravel_toon::Error>(())
/// ```
pub trait ToToon {
    /// Encodes the value with the application's config.
    ///
    /// # Errors
    ///
    /// Errors when the value can't be serialized to JSON.
    fn to_toon(&self) -> Result<String>;
}

impl<T: Serialize + ?Sized> ToToon for T {
    fn to_toon(&self) -> Result<String> {
        encode(self)
    }
}

/// A handler response whose body is the value encoded as TOON, with the application's config.
///
/// ```
/// use laravel_toon::ToonResponse;
/// # #[derive(serde::Serialize)] struct Product { id: u64 }
///
/// async fn products() -> ToonResponse<Vec<Product>> {
///     ToonResponse(vec![Product { id: 1 }, Product { id: 2 }])
/// }
/// ```
#[derive(Clone, Debug)]
pub struct ToonResponse<T>(pub T);

impl<T: Serialize> IntoResponse for ToonResponse<T> {
    fn into_response(self) -> Response {
        match encode(&self.0) {
            Ok(body) => body.with_header("content-type", CONTENT_TYPE_TOON),
            Err(error) => laravel::Error::new(500, error).into_response(),
        }
    }
}

/// Sets the default [`ToonConfig`]. Change it in `with_config`:
///
/// ```
/// use laravel::Application;
/// use laravel_toon::{Omit, ToonConfig, ToonServiceProvider};
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(ToonServiceProvider);
///     })
///     .with_config(|config, _| {
///         config.section_mut::<ToonConfig>().omit = vec![Omit::Null];
///     });
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct ToonServiceProvider;

impl ServiceProvider for ToonServiceProvider {
    fn config(&self, config: &mut Config, _env: &Env) {
        config.set(ToonConfig::default());
    }
}
