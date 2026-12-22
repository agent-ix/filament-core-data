// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shared Arrow schema, batch encoder and semantic decoder.

use super::{invalid, Result, SourceKind};
use arrow_array::{
    Array, ArrayRef, BooleanArray, Decimal128Array, Float64Array, ListArray, RecordBatch,
    StringArray, StructArray, UInt64Array,
};
use arrow_buffer::{NullBuffer, OffsetBuffer, ScalarBuffer};
use arrow_schema::{DataType, Field, Schema, SchemaRef};
use ix_trace_rs::implements;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone)]
struct Member {
    name: &'static str,
    kind: Shape,
    presence: Presence,
}

#[derive(Clone, Copy, PartialEq)]
enum Presence {
    Required,
    Nullable,
    Optional,
}

#[derive(Clone)]
enum Shape {
    Text,
    Boolean,
    Natural,
    Real,
    Decimal,
    Json,
    Struct(Vec<Member>),
    Open(Vec<Member>),
    List(Box<Shape>, bool),
}

use Presence::{Nullable, Optional, Required};
use Shape::{Boolean, Decimal, Json, Natural, Real, Text};

fn member(name: &'static str, kind: Shape, presence: Presence) -> Member {
    Member {
        name,
        kind,
        presence,
    }
}

fn list(fields: Vec<Member>) -> Shape {
    Shape::List(Box::new(Shape::Struct(fields)), false)
}

fn texts() -> Shape {
    Shape::List(Box::new(Text), false)
}

fn observations() -> Shape {
    list(vec![
        member("metric", Text, Required),
        member("planId", Text, Required),
        member("definitionVersion", Text, Required),
        member("state", Text, Required),
        member("value", Real, Nullable),
        member("unit", Text, Required),
        member("shape", Text, Required),
        member(
            "population",
            Shape::Open(vec![
                member("examined", Real, Optional),
                member("matched", Real, Optional),
                member("complete", Boolean, Optional),
                member("identity", Json, Optional),
                member("repetitions", Json, Optional),
            ]),
            Optional,
        ),
        member("dimensions", Json, Optional),
        member("reason", Text, Optional),
    ])
}

fn measurement() -> Vec<Member> {
    vec![
        member("schemaVersion", Natural, Required),
        member("collectionId", Text, Required),
        member("subject", Text, Required),
        member("scope", Json, Nullable),
        member("toolIdentity", Text, Required),
        member("toolVersion", Text, Required),
        member("configDigest", Text, Required),
        member("timestamp", Text, Required),
        member("sourceRevision", Text, Required),
        member("corpusRevision", Text, Optional),
        member("environment", Json, Required),
        member("verificationStack", Json, Optional),
        member("observations", observations(), Required),
        member("rawEvidence", Json, Optional),
    ]
}

fn evidence(kind: SourceKind) -> Vec<Member> {
    let mut fields = vec![
        member("schemaVersion", Natural, Required),
        member("suite", Text, Required),
        member("commit", Text, Required),
        member("tool", Text, Required),
        member("timestamp", Text, Required),
        member("evidenceKind", Text, Optional),
    ];
    if kind == SourceKind::Run {
        fields.push(member(
            "entries",
            list(vec![
                member("symbol", Text, Required),
                member("outcome", Text, Required),
                member("score", Real, Optional),
                member("metric", Text, Optional),
                member("traceIds", texts(), Optional),
                member("config", Json, Optional),
            ]),
            Required,
        ));
    } else {
        fields.extend([
            member("ruleset", Text, Optional),
            member("rulesEvaluated", Natural, Optional),
            member(
                "findings",
                list(vec![
                    member("ruleId", Text, Required),
                    member("severity", Text, Optional),
                    member("message", Text, Optional),
                    member("path", Text, Optional),
                    member("line", Natural, Optional),
                    member("traceIds", texts(), Optional),
                ]),
                Required,
            ),
        ]);
    }
    fields
}

fn exact_control() -> Vec<Member> {
    vec![
        member("schemaVersion", Natural, Required),
        member("id", Text, Required),
        member("timestamp", Text, Required),
        member("amount", Decimal, Required),
        member("notes", Shape::List(Box::new(Text), true), Optional),
    ]
}

pub(super) struct Mapping {
    fields: Vec<Member>,
    schema: SchemaRef,
}

impl Mapping {
    #[implements("FR-166-AC-1", "FR-168-AC-1")]
    pub(super) fn new(
        kind: SourceKind,
        revision: u8,
        metadata: HashMap<String, String>,
    ) -> Result<Self> {
        let mut provenance = vec![
            member("repository", Text, Required),
            member("revision", Text, Required),
            member("relativePath", Text, Required),
            member("sourceDigest", Text, Required),
            member("sourceExport", Text, Required),
            member("contractRevision", Text, Required),
            member("recordId", Text, Required),
        ];
        if revision == 2 {
            provenance.push(member("sourceUri", Text, Optional));
        }
        let record = match kind {
            SourceKind::Measurement => measurement(),
            SourceKind::Run | SourceKind::Finding => evidence(kind),
            SourceKind::DecimalControl => exact_control(),
        };
        let fields = vec![
            member("provenance", Shape::Struct(provenance), Required),
            member("record", Shape::Struct(record), Required),
        ];
        let mut ids = HashSet::new();
        let schema = fields
            .iter()
            .map(|field| field.arrow(kind.export(), &mut ids))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            fields,
            schema: Arc::new(Schema::new_with_metadata(schema, metadata)),
        })
    }

    pub(super) fn schema(&self) -> SchemaRef {
        self.schema.clone()
    }

    #[implements("FR-166-AC-1", "FR-166-AC-2")]
    pub(super) fn encode(&self, rows: &[Value]) -> Result<RecordBatch> {
        let values: Vec<_> = rows.iter().map(Some).collect();
        let fields = self.schema.fields();
        let cols = encode_fields(&self.fields, fields, &values, false)?;
        Ok(RecordBatch::try_new(self.schema(), cols)?)
    }

    #[implements("FR-166-AC-1", "FR-166-AC-2")]
    pub(super) fn decode(&self, batch: &RecordBatch) -> Result<Vec<Value>> {
        if batch.schema().fields() != self.schema.fields() {
            return Err(invalid(
                "physical batch fields differ from the declared mapping",
            ));
        }
        (0..batch.num_rows())
            .map(|row| decode_fields(&self.fields, batch.columns(), row, false).map(Value::Object))
            .collect()
    }

    pub(super) fn equivalent(&self, source: &Value, observed: &Value) -> bool {
        equivalent(&Shape::Struct(self.fields.clone()), source, observed)
    }
}

impl Member {
    fn arrow(&self, parent: &str, ids: &mut HashSet<i32>) -> Result<Field> {
        let path = format!("{parent}/{}", self.name);
        let typ = if self.presence == Optional {
            DataType::Struct(
                vec![arrow_field(
                    "value",
                    &format!("{path}/value"),
                    true,
                    self.kind.arrow_type(&format!("{path}/value"), ids)?,
                    ids,
                )?]
                .into(),
            )
        } else {
            self.kind.arrow_type(&path, ids)?
        };
        arrow_field(self.name, &path, self.presence != Required, typ, ids)
    }
}

fn arrow_field(
    name: &str,
    identity: &str,
    nullable: bool,
    typ: DataType,
    ids: &mut HashSet<i32>,
) -> Result<Field> {
    let digest = Sha256::digest(identity.as_bytes());
    let id = i32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) & i32::MAX;
    if id == 0 || !ids.insert(id) {
        return Err(invalid("colliding physical field ID"));
    }
    let mut metadata = HashMap::from([
        ("filament:field_identity".to_owned(), identity.to_owned()),
        (
            parquet::arrow::PARQUET_FIELD_ID_META_KEY.to_owned(),
            id.to_string(),
        ),
    ]);
    if identity.ends_with("/amount") {
        metadata.insert("filament:unit".to_owned(), "control-unit".to_owned());
    }
    Ok(Field::new(name, typ, nullable).with_metadata(metadata))
}

impl Shape {
    fn arrow_type(&self, path: &str, ids: &mut HashSet<i32>) -> Result<DataType> {
        Ok(match self {
            Text | Json => DataType::Utf8,
            Boolean => DataType::Boolean,
            Natural => DataType::UInt64,
            Real => DataType::Float64,
            Decimal => DataType::Decimal128(18, 4),
            Self::List(item, nullable) => {
                let identity = format!("{path}/item");
                let typ = item.arrow_type(&identity, ids)?;
                DataType::List(Arc::new(arrow_field(
                    "item", &identity, *nullable, typ, ids,
                )?))
            }
            Self::Struct(fields) | Self::Open(fields) => {
                let mut members = fields
                    .iter()
                    .map(|field| field.arrow(path, ids))
                    .collect::<Result<Vec<_>>>()?;
                if matches!(self, Self::Open(_)) {
                    members.push(arrow_field(
                        "_extensions",
                        &format!("{path}/_extensions"),
                        true,
                        DataType::Utf8,
                        ids,
                    )?);
                }
                DataType::Struct(members.into())
            }
        })
    }
}

fn encode_fields(
    fields: &[Member],
    physical: &[Arc<Field>],
    rows: &[Option<&Value>],
    open: bool,
) -> Result<Vec<ArrayRef>> {
    let objects = rows
        .iter()
        .map(|row| {
            row.map(|v| v.as_object().ok_or_else(|| invalid("expected a record")))
                .transpose()
        })
        .collect::<Result<Vec<_>>>()?;
    if !open {
        for object in objects.iter().flatten() {
            if let Some(unknown) = object
                .keys()
                .find(|key| !fields.iter().any(|f| f.name == *key))
            {
                return Err(invalid(format!("unmapped member {unknown}")));
            }
        }
    }
    let mut arrays = fields
        .iter()
        .zip(physical)
        .map(|(member, field)| {
            let values = objects
                .iter()
                .map(|obj| obj.and_then(|obj| obj.get(member.name)))
                .collect::<Vec<_>>();
            if member.presence != Optional {
                for (object, value) in objects.iter().zip(&values) {
                    if object.is_some()
                        && (value.is_none()
                            || member.presence == Required && value == &Some(&Value::Null))
                    {
                        return Err(invalid(format!(
                            "missing or null required field {}",
                            member.name
                        )));
                    }
                }
                return encode_values(&member.kind, field.data_type(), &values);
            }
            let DataType::Struct(children) = field.data_type() else {
                return Err(invalid("expected presence struct"));
            };
            let child = encode_values(&member.kind, children[0].data_type(), &values)?;
            Ok(Arc::new(StructArray::try_new(
                children.clone(),
                vec![child],
                validity(&values, true),
            )?) as ArrayRef)
        })
        .collect::<Result<Vec<_>>>()?;
    if open {
        let extras = objects
            .iter()
            .map(|object| {
                object
                    .map(|object| {
                        let extra = object
                            .iter()
                            .filter(|(name, _)| !fields.iter().any(|field| field.name == *name))
                            .map(|(name, value)| (name.clone(), value.clone()))
                            .collect::<Map<_, _>>();
                        serde_json::to_string(&extra)
                    })
                    .transpose()
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        arrays.push(Arc::new(StringArray::from(extras)));
    }
    Ok(arrays)
}

fn validity(values: &[Option<&Value>], present_null: bool) -> Option<NullBuffer> {
    let bits: Vec<_> = values
        .iter()
        .map(|value| value.is_some_and(|v| present_null || !v.is_null()))
        .collect();
    bits.iter().any(|bit| !bit).then(|| NullBuffer::from(bits))
}

fn encode_values(
    shape: &Shape,
    physical: &DataType,
    values: &[Option<&Value>],
) -> Result<ArrayRef> {
    let checked = |test: fn(&Value) -> bool| -> Result<()> {
        if values.iter().flatten().any(|v| !v.is_null() && !test(v)) {
            return Err(invalid(format!("unexpected value for {physical:?}")));
        }
        Ok(())
    };
    Ok(match shape {
        Text => {
            checked(Value::is_string)?;
            Arc::new(StringArray::from_iter(
                values.iter().map(|v| v.and_then(Value::as_str)),
            ))
        }
        Boolean => {
            checked(Value::is_boolean)?;
            Arc::new(BooleanArray::from_iter(
                values.iter().map(|v| v.and_then(Value::as_bool)),
            ))
        }
        Natural => {
            checked(|v| v.as_u64().is_some())?;
            Arc::new(UInt64Array::from_iter(
                values.iter().map(|v| v.and_then(Value::as_u64)),
            ))
        }
        Real => {
            checked(|v| v.as_f64().is_some_and(f64::is_finite))?;
            Arc::new(Float64Array::from_iter(
                values.iter().map(|v| v.and_then(Value::as_f64)),
            ))
        }
        Decimal => {
            let loaded = values
                .iter()
                .map(|v| v.filter(|v| !v.is_null()).map(decimal).transpose())
                .collect::<Result<Vec<_>>>()?;
            Arc::new(Decimal128Array::from(loaded).with_precision_and_scale(18, 4)?)
        }
        Json => {
            let loaded = values
                .iter()
                .map(|v| {
                    v.filter(|v| !v.is_null())
                        .map(serde_json::to_string)
                        .transpose()
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Arc::new(StringArray::from(loaded))
        }
        Shape::Struct(fields) | Shape::Open(fields) => {
            let DataType::Struct(children) = physical else {
                return Err(invalid("expected struct schema"));
            };
            let rows: Vec<_> = values.iter().map(|v| v.filter(|v| !v.is_null())).collect();
            let cols = encode_fields(fields, children, &rows, matches!(shape, Shape::Open(_)))?;
            Arc::new(StructArray::try_new(
                children.clone(),
                cols,
                validity(values, false),
            )?)
        }
        Shape::List(shape, nullable) => {
            let DataType::List(field) = physical else {
                return Err(invalid("expected list schema"));
            };
            checked(Value::is_array)?;
            let mut offsets = vec![0_i32];
            let mut items = Vec::new();
            for value in values {
                if let Some(sequence) = value.and_then(Value::as_array) {
                    if !nullable && sequence.iter().any(Value::is_null) {
                        return Err(invalid("non-null list element is null"));
                    }
                    items.extend(sequence.iter().map(Some));
                }
                offsets.push(
                    i32::try_from(items.len()).map_err(|_| invalid("list offsets overflow"))?,
                );
            }
            let child = encode_values(shape, field.data_type(), &items)?;
            Arc::new(ListArray::try_new(
                field.clone(),
                OffsetBuffer::new(ScalarBuffer::from(offsets)),
                child,
                validity(values, false),
            )?)
        }
    })
}

fn decode_fields(
    fields: &[Member],
    arrays: &[ArrayRef],
    row: usize,
    open: bool,
) -> Result<Map<String, Value>> {
    let mut object = Map::new();
    for (field, array) in fields.iter().zip(arrays) {
        if field.presence == Optional {
            let wrapper = down::<StructArray>(array.as_ref())?;
            if !wrapper.is_null(row) {
                object.insert(
                    field.name.to_owned(),
                    decode_value(&field.kind, wrapper.column(0).as_ref(), row)?,
                );
            }
        } else {
            let value = decode_value(&field.kind, array.as_ref(), row)?;
            if field.presence == Required && value.is_null() {
                return Err(invalid(format!(
                    "required physical value {} is null",
                    field.name
                )));
            }
            object.insert(field.name.to_owned(), value);
        }
    }
    if open {
        let entries = down::<StringArray>(arrays[fields.len()].as_ref())?;
        if !entries.is_null(row) {
            let extras: Map<String, Value> = serde_json::from_str(entries.value(row))?;
            for (key, value) in extras {
                if fields.iter().any(|f| f.name == key) || object.insert(key, value).is_some() {
                    return Err(invalid("extension shadows a modeled field"));
                }
            }
        }
    }
    Ok(object)
}

fn down<T: 'static>(array: &dyn Array) -> Result<&T> {
    array
        .as_any()
        .downcast_ref()
        .ok_or_else(|| invalid("physical array type differs"))
}

fn decode_value(shape: &Shape, array: &dyn Array, row: usize) -> Result<Value> {
    if array.is_null(row) {
        return Ok(Value::Null);
    }
    Ok(match shape {
        Text => Value::from(down::<StringArray>(array)?.value(row)),
        Boolean => Value::from(down::<BooleanArray>(array)?.value(row)),
        Natural => Value::from(down::<UInt64Array>(array)?.value(row)),
        Real => Value::Number(
            serde_json::Number::from_f64(down::<Float64Array>(array)?.value(row))
                .ok_or_else(|| invalid("non-finite measured value"))?,
        ),
        Decimal => Value::String(decimal_text(down::<Decimal128Array>(array)?.value(row))),
        Json => serde_json::from_str(down::<StringArray>(array)?.value(row))?,
        Shape::Struct(fields) | Shape::Open(fields) => Value::Object(decode_fields(
            fields,
            down::<StructArray>(array)?.columns(),
            row,
            matches!(shape, Shape::Open(_)),
        )?),
        Shape::List(item, _) => {
            let values = down::<ListArray>(array)?.value(row);
            Value::Array(
                (0..values.len())
                    .map(|i| decode_value(item, values.as_ref(), i))
                    .collect::<Result<_>>()?,
            )
        }
    })
}

fn decimal(value: &Value) -> Result<i128> {
    let rejected = || invalid("exact decimal requires canonical scale 4 and precision 18");
    let text = value.as_str().ok_or_else(rejected)?;
    let (whole, fraction) = text
        .trim_start_matches('-')
        .split_once('.')
        .ok_or_else(rejected)?;
    if whole.is_empty()
        || whole.len() + fraction.len() > 18
        || fraction.len() != 4
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(rejected());
    }
    let digits = format!("{whole}{fraction}")
        .parse::<i128>()
        .map_err(|_| rejected())?;
    let digits = if text.starts_with('-') {
        -digits
    } else {
        digits
    };
    if text != decimal_text(digits) {
        return Err(rejected());
    }
    Ok(digits)
}

fn decimal_text(value: i128) -> String {
    let magnitude = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{}.{:04}", magnitude / 10_000, magnitude % 10_000)
}

fn equivalent(shape: &Shape, left: &Value, right: &Value) -> bool {
    if left == right {
        return true;
    }
    match (shape, left, right) {
        (Real, Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Shape::Struct(fields) | Shape::Open(fields), Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter().all(|(name, value)| {
                    b.get(name).is_some_and(|other| {
                        fields.iter().find(|field| field.name == name).map_or_else(
                            || value == other,
                            |field| equivalent(&field.kind, value, other),
                        )
                    })
                })
        }
        (Shape::List(item, _), Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equivalent(item, a, b))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-166-AC-1")]
    #[test]
    fn a_natural_column_refuses_negative_zero_read_from_text() {
        let negative: Value = serde_json::from_str("-0").unwrap();
        assert!(encode_values(&Natural, &DataType::UInt64, &[Some(&negative)]).is_err());
        let zero: Value = serde_json::from_str("0").unwrap();
        assert!(encode_values(&Natural, &DataType::UInt64, &[Some(&zero)]).is_ok());
    }
}
