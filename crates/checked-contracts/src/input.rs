//! Native projections and phase-specific inputs for checked observations.

use crate::{CallableRef, CheckRef, DecisionRef, Failure, FailureCode, Phase, Runtime};
use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Qualified scalar kinds at the pinned FSL observation boundary.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// A Boolean.
    Boolean,
    /// An integer with no floating-point conversion.
    Integer,
    /// A text value.
    Text,
}

/// Exact scalar data serialized according to the FSL state wire vocabulary.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum NativeValue {
    /// Boolean payload.
    Boolean { boolean: bool },
    /// Integer payload using an exact canonical decimal string.
    Integer { integer: String },
    /// Text payload.
    Text { kind: &'static str, text: String },
}

impl ValueKind {
    /// Adapts one generated Serde scalar to the FSL wire kind.
    #[implements("FR-162-AC-3", "FR-163-AC-3", "FR-187-AC-2")]
    pub fn encode(self, value: &Value) -> Result<NativeValue, Failure> {
        match (self, value) {
            (_, Value::Null) => Err(FailureCode::Unsupported.into()),
            (Self::Boolean, Value::Bool(boolean)) => Ok(NativeValue::Boolean { boolean: *boolean }),
            (Self::Integer, Value::Number(number)) => integer(&number.to_string()),
            (Self::Integer, Value::String(number)) => integer(number),
            (Self::Text, Value::String(text)) => Ok(NativeValue::Text {
                kind: "text",
                text: text.clone(),
            }),
            _ => Err(FailureCode::InvalidInput.into()),
        }
    }
}

fn integer(value: &str) -> Result<NativeValue, Failure> {
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty()
        || !digits.bytes().all(|digit| digit.is_ascii_digit())
        || (digits.starts_with('0') && value != "0")
    {
        return Err(FailureCode::InvalidInput.into());
    }
    Ok(NativeValue::Integer {
        integer: value.to_owned(),
    })
}

/// Projection derived from the same record as the generated Serde model.
pub type ReceiverModel = ReceiverModelRef<'static>;

#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct ReceiverModelRef<'a> {
    /// Full Core Data owner identity.
    pub owner: &'a str,
    /// The model-declared identity member, when a scalar key is supported.
    pub key: Option<&'a str>,
    /// Ordered wire field names and scalar kinds, or an unsupported shape.
    pub fields: Option<&'a [(&'a str, ValueKind)]>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReceiverId {
    pub(crate) population: String,
    pub(crate) key: String,
}

/// A typed receiver observation with explicit population coverage.
pub struct Receiver<'a, T> {
    population: &'a str,
    value: &'a T,
    complete_singleton: bool,
}

impl<'a, T> Receiver<'a, T> {
    /// Attests that this receiver is the only member of this population at this observation.
    pub fn complete_singleton(population: &'a str, value: &'a T) -> Self {
        Self {
            population,
            value,
            complete_singleton: true,
        }
    }

    /// Identifies a receiver when the complete population is unknown or has other members.
    pub fn partial(population: &'a str, value: &'a T) -> Self {
        Self {
            population,
            value,
            complete_singleton: false,
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Snapshot {
    #[serde(skip)]
    pub(crate) id: ReceiverId,
    #[serde(rename = "type")]
    pub(crate) owner: String,
    pub(crate) key: String,
    pub(crate) fields: BTreeMap<String, NativeValue>,
}

impl ReceiverModelRef<'_> {
    #[implements("FR-162-AC-1", "FR-162-AC-2", "FR-163-AC-2")]
    fn snapshot<T: Serialize>(
        self,
        receiver: &Receiver<'_, T>,
        needs_identity: bool,
    ) -> Result<Snapshot, Failure> {
        if !receiver.complete_singleton || receiver.population.is_empty() {
            return Err(FailureCode::MissingInput.into());
        }
        let fields = self.fields.ok_or(FailureCode::Unsupported)?;
        let wire = serde_json::to_value(receiver.value).map_err(|_| FailureCode::InvalidInput)?;
        let wire = wire.as_object().ok_or(FailureCode::InvalidInput)?;
        let key = match self.key {
            Some(name) => match wire.get(name) {
                Some(Value::String(text)) if !text.is_empty() => text.clone(),
                Some(Value::Number(number)) => number.to_string(),
                _ => return Err(FailureCode::MissingInput.into()),
            },
            None if needs_identity => return Err(FailureCode::Unsupported.into()),
            None => "receiver".to_owned(),
        };
        let fields = fields
            .iter()
            .map(|(name, kind)| {
                let value = wire.get(*name).ok_or(FailureCode::MissingInput)?;
                Ok(((*name).to_owned(), kind.encode(value)?))
            })
            .collect::<Result<_, Failure>>()?;
        Ok(Snapshot {
            owner: self.owner.to_owned(),
            id: ReceiverId {
                population: receiver.population.to_owned(),
                key: key.clone(),
            },
            key,
            fields,
        })
    }

    /// Checks the selected invariant on this native snapshot.
    #[implements("FR-162-AC-1")]
    pub fn invariant<'a, T: Serialize>(
        self,
        runtime: &Runtime<'_>,
        check: &'a CheckRef<'a>,
        receiver: &Receiver<'_, T>,
    ) -> DecisionRef<'a> {
        let outcome = (|| {
            if check.owner != self.owner || check.phase != Phase::Invariant {
                return Err(FailureCode::Binding.into());
            }
            let current = self.snapshot(receiver, false)?;
            runtime.evaluate(check, crate::driver::Input::Current(&current))
        })();
        DecisionRef { check, outcome }
    }
}

/// One generated operation schema and its typed boundary helpers.
pub type Operation = OperationRef<'static>;

#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct OperationRef<'a> {
    /// Receiver shape from the generated record.
    pub receiver: ReceiverModelRef<'a>,
    /// Full operation identity and name.
    pub callable: CallableRef<'a>,
    /// Argument wire names and kinds, or an unsupported parameter shape.
    pub parameters: Option<&'a [(&'a str, ValueKind)]>,
    /// Void or supported result kind, or an unsupported result shape.
    pub result: Option<Option<ValueKind>>,
}

/// Immutable prior state and encoded arguments for one application invocation.
pub type Capture = CaptureRef<'static>;

#[doc(hidden)]
#[derive(Debug)]
pub struct CaptureRef<'a> {
    operation: OperationRef<'a>,
    snapshot: Snapshot,
    parameters: BTreeMap<String, NativeValue>,
}

/// Application completion passed to an After check.
#[derive(Clone, Copy, Debug)]
pub enum Completion<T> {
    /// An operation returned its typed result. Use unit for void.
    Returned(T),
    /// A successful operation's result is unavailable.
    Missing,
    /// No operation was attempted.
    Skipped,
    /// An operation was attempted and failed.
    Failed,
}

impl<'a> OperationRef<'a> {
    /// Captures the receiver and arguments before the application mutates state.
    #[implements("FR-162-AC-2")]
    pub fn prepare<T: Serialize, A: Serialize>(
        &self,
        prior: &Receiver<'_, T>,
        arguments: &A,
    ) -> Result<CaptureRef<'a>, Failure> {
        let fields = self.parameters.ok_or(FailureCode::Unsupported)?;
        let arguments = serde_json::to_value(arguments).map_err(|_| FailureCode::InvalidInput)?;
        let arguments = arguments.as_object().ok_or(FailureCode::InvalidInput)?;
        let parameters = fields
            .iter()
            .map(|(name, kind)| {
                let value = arguments.get(*name).ok_or(FailureCode::MissingInput)?;
                Ok(((*name).to_owned(), kind.encode(value)?))
            })
            .collect::<Result<_, Failure>>()?;
        Ok(CaptureRef {
            operation: *self,
            snapshot: self.receiver.snapshot(prior, true)?,
            parameters,
        })
    }
}

impl CaptureRef<'_> {
    pub(crate) fn receiver_id(&self) -> &ReceiverId {
        &self.snapshot.id
    }

    /// Checks a precondition using the captured pre-state and arguments.
    #[implements("FR-162-AC-2")]
    pub fn before<'a>(&self, runtime: &Runtime<'_>, check: &'a CheckRef<'a>) -> DecisionRef<'a> {
        let outcome = self
            .match_check(check, Phase::Before)
            .and_then(|()| runtime.evaluate(check, self.invocation(None, None)));
        DecisionRef { check, outcome }
    }

    /// Checks a postcondition after application completion.
    #[implements("FR-163-AC-1", "FR-163-AC-2", "FR-163-AC-3")]
    pub fn after<'a, T: Serialize, R: Serialize>(
        &self,
        runtime: &Runtime<'_>,
        check: &'a CheckRef<'a>,
        final_state: Option<&Receiver<'_, T>>,
        completion: Completion<R>,
    ) -> DecisionRef<'a> {
        let outcome = (|| {
            self.match_check(check, Phase::After)?;
            let result = match completion {
                Completion::Skipped => return Err(FailureCode::Skipped.into()),
                Completion::Failed => return Err(FailureCode::OperationFailed.into()),
                Completion::Missing => return Err(FailureCode::MissingInput.into()),
                Completion::Returned(result) => result,
            };
            let final_state = final_state.ok_or(FailureCode::MissingInput)?;
            let post = self.operation.receiver.snapshot(final_state, true)?;
            if post.id != self.snapshot.id {
                return Err(FailureCode::InvalidInput.into());
            }
            let result_kind = self.operation.result.ok_or(FailureCode::Unsupported)?;
            let result = result_kind
                .map(|kind| {
                    let value =
                        serde_json::to_value(result).map_err(|_| FailureCode::InvalidInput)?;
                    kind.encode(&value)
                })
                .transpose()?;
            runtime.evaluate(check, self.invocation(Some(&post), result))
        })();
        DecisionRef { check, outcome }
    }

    fn match_check(&self, check: &CheckRef<'_>, phase: Phase) -> Result<(), Failure> {
        if check.phase == phase
            && check.owner == self.operation.receiver.owner
            && check.callable == Some(self.operation.callable)
        {
            Ok(())
        } else {
            Err(FailureCode::Binding.into())
        }
    }

    fn invocation<'a>(
        &'a self,
        post: Option<&'a Snapshot>,
        result: Option<NativeValue>,
    ) -> crate::driver::Input<'a> {
        crate::driver::Input::Invocation {
            pre: &self.snapshot,
            post,
            parameters: &self.parameters,
            result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-162-AC-3", "FR-187-AC-2")]
    #[test]
    fn integer_adaptation_refuses_negative_zero_read_from_text() {
        let negative: Value = serde_json::from_str("-0").unwrap();
        assert_eq!(
            ValueKind::Integer.encode(&negative).unwrap_err().code,
            FailureCode::InvalidInput
        );
        let zero: Value = serde_json::from_str("0").unwrap();
        assert!(matches!(
            ValueKind::Integer.encode(&zero),
            Ok(NativeValue::Integer { integer }) if integer == "0"
        ));
    }
}
