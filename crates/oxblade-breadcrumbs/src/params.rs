use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Error, Result};

/// The parameters a definition receives, as PHP passes `...$params` to a closure.
///
/// Parameters are JSON, whatever their origin: a caller's `json!(post)`, a template argument, a
/// route parameter or an override. Read them by position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Params<'a>(&'a [Value]);

impl<'a> Params<'a> {
    /// Wraps parameters.
    pub fn new(values: &'a [Value]) -> Self {
        Self(values)
    }

    /// Every parameter, in order.
    pub fn as_slice(&self) -> &'a [Value] {
        self.0
    }

    /// How many parameters there are.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no parameters.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The parameter at `index`.
    pub fn get(&self, index: usize) -> Option<&'a Value> {
        self.0.get(index)
    }

    /// The parameter at `index`.
    ///
    /// # Errors
    ///
    /// `Error::MissingParameter` when the call supplied fewer parameters.
    pub fn value(&self, index: usize) -> Result<&'a Value> {
        self.0.get(index).ok_or(Error::MissingParameter { index })
    }

    /// The parameter at `index`, as a string.
    ///
    /// # Errors
    ///
    /// `Error::MissingParameter` when it is absent, `Error::NotAString` when it is not a string.
    pub fn string(&self, index: usize) -> Result<&'a str> {
        self.value(index)?
            .as_str()
            .ok_or(Error::NotAString { index })
    }

    /// The parameter at `index`, converted to `T` from its JSON.
    ///
    /// PHP coerces an integer to a string when a closure interpolates it. Here a number is read
    /// with `typed`, or turned into text with [`serde_json::Value::to_string`] through `value`.
    ///
    /// # Errors
    ///
    /// `Error::MissingParameter` when it is absent, `Error::WrongParameter` when the JSON does
    /// not fit `T`.
    pub fn typed<T: DeserializeOwned>(&self, index: usize) -> Result<T> {
        let value = self.value(index)?;
        serde_json::from_value(value.clone()).map_err(|error| Error::WrongParameter {
            index,
            message: error.to_string(),
        })
    }
}

impl<'a> From<&'a [Value]> for Params<'a> {
    fn from(values: &'a [Value]) -> Self {
        Self(values)
    }
}

impl<'a> IntoIterator for Params<'a> {
    type Item = &'a Value;
    type IntoIter = std::slice::Iter<'a, Value>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
