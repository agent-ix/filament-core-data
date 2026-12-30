//! The cross-field rules, and the package-context rules.
//!
//! Every code emitted here has a `conformance/diagnostic-codes.json` row, and
//! `crates/semantic-ir/RULES.md` cites the clause each rule was derived from.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use ix_trace_rs::implements;

use crate::diag::{child, index, locus_for, owner_for, Located, Severity};
use crate::json::Json;
use crate::regex262;
use crate::schema::{is_quantity_type_ref, SCHEMA_VIOLATION};
use crate::vocabulary::Shape;
use crate::{ImportedExports, Suppression};

/// The limits the cross-field rules run under, each used as the caller gives
/// it.
///
/// No depth is compiled in: every walk the rules make keeps its own state on
/// the heap and ends on the graph it walks, so a chain, a cycle or a hierarchy
/// of any length is walked on any thread. A caller that wants a depth report
/// sets one here.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuleLimits {
    /// The most links an acyclic alias chain may hold, or `None` for no limit.
    /// A longer chain is reported `DEPTH_LIMIT_EXCEEDED` at the node that
    /// exceeds it, and a cycle is reported as a cycle however long the chain
    /// before it closes.
    pub alias_depth: Option<usize>,
}

/// The prefix a native type reference carries (gap 1 of FCD #199/#200): a
/// kernel scalar mints no document node, so a `typeRef`, `target`, sequence
/// `items`, map `values`, variant `payloadType` or constraint `appliesTo`
/// naming one resolves against this closed set instead of `document.types`.
pub const NATIVE_PREFIX: &str = "ix://filament/native/";

/// The native clock type reference: a clock is no IR scalar or document node.
const CLOCK_TYPE_REF: &str = "ix://filament/native/Clock";
const INVALID_CLOCK_MEMBER: &str = "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER";
const INVALID_QUANTITY_MEMBER: &str = "agent-ix.semantic-ir.INVALID_QUANTITY_MEMBER";

// These references have position-specific rules; ordinary identity members
// continue to use their own resolution rules.
pub(crate) fn special_type_ref(identity: &str) -> bool {
    identity == CLOCK_TYPE_REF || identity.starts_with("ix://filament/unit/")
}

/// What a clock or quantity type reference, directly or through an alias
/// chain, makes of a member or a constraint subject.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Special {
    Clock,
    Quantity,
}

const INEXACT_INTEGER: &str = "agent-ix.semantic-ir.INEXACT_INTEGER";
const INEXACT_NUMBER: &str = "agent-ix.semantic-ir.INEXACT_NUMBER";
const INTEGER_OUTSIDE_I128: &str = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
const INVALID_DEFAULT_VALUE: &str = "agent-ix.semantic-ir.INVALID_DEFAULT_VALUE";

/// The FR-032 kernel scalar library's names, each with the `irScalar` value
/// `KernelScalar::ir_scalar` (`crates/extraction-frontend/src/scalars.rs`)
/// gives it; this reader carries the same closed set independently, since it
/// decides IR documents no producer crate is assumed.
const NATIVE_SCALARS: &[(&str, &str)] = &[
    ("UUID", "uuid"),
    ("Boolean", "boolean"),
    ("Integer", "integer"),
    ("Decimal", "decimal"),
    ("Float32", "float32"),
    ("Float64", "float64"),
    ("String", "string"),
    ("Timestamp", "datetime"),
    ("Date", "date"),
    ("Duration", "duration"),
    ("Bytes", "bytes"),
    ("JsonObject", "any"),
    // The model document's text name (FSpec FR-056): scalar `string`, its
    // bounds `minLength`/`maxLength` and its profile the `format`
    // `text-profile:<profile>`. It is not an FR-032 kernel scalar.
    ("Text", "string"),
    // The model document's rational name (FSL FR-056, FR-146 "The native
    // set"): scalar `string`, instance form the canonical rational string.
    // It is not an FR-032 kernel scalar and carries no `decimal` policy.
    ("Rational", "string"),
];

/// The `irScalar` value a native type reference names, when `identity` is
/// one and the library declares its name.
pub fn native_scalar(identity: &str) -> Option<&'static str> {
    let name = identity.strip_prefix(NATIVE_PREFIX)?;
    NATIVE_SCALARS
        .iter()
        .find(|(declared, _)| *declared == name)
        .map(|(_, scalar)| *scalar)
}

/// Whether `identity` resolves: a document declares it, or it is a native
/// type reference.
fn resolves(declared: &HashSet<String>, identity: &str) -> bool {
    native_scalar(identity).is_some() || declared.contains(identity)
}

/// What an identity resolves to, for the applicability table and the unit
/// rule: a document type definition, reached directly or through an alias
/// chain or a field's own `typeRef`; or a native type reference, which
/// resolves to no document node (gap 1 of FCD #199/#200).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved<'a> {
    /// A document type definition, reached directly or through an alias
    /// chain or a field's own `typeRef`.
    Node(&'a Json),
    /// A native type reference, resolved to the kernel scalar it names
    /// (gap 1 of FCD #199/#200).
    Native(&'static str),
}

/// How an `Option<T>` member was written (FR-148): the two spellings are one
/// type and differ in reach only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionSpelling {
    /// The member's `typeRef` names an option value type.
    Type,
    /// The member has presence `optional`.
    Presence,
}

/// The `Option<T>` a member is: `T`'s type reference and its spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemberOption<'a> {
    /// The type reference of `T`.
    pub inner: &'a str,
    /// Which spelling wrote the option.
    pub spelling: OptionSpelling,
}

/// Every place in the IR where a reference to a type can occur.
///
/// Keep this list as the single inventory used by [`Document::type_positions`]
/// and by its coverage tests.  Rules which depend on the resolved subject of
/// a type reference must consume that traversal rather than growing another
/// position-specific loop in `per_type`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TypePositionKind {
    FieldType,
    ParameterType,
    OperationReturn,
    ConstraintSubject,
    AliasTarget,
    ReferenceTarget,
    SequenceItems,
    MapValues,
    VariantPayload,
    TuplePosition,
    OptionInner,
}

impl TypePositionKind {
    const ALL: &'static [Self] = &[
        Self::FieldType,
        Self::ParameterType,
        Self::OperationReturn,
        Self::ConstraintSubject,
        Self::AliasTarget,
        Self::ReferenceTarget,
        Self::SequenceItems,
        Self::MapValues,
        Self::VariantPayload,
        Self::TuplePosition,
        Self::OptionInner,
    ];

    fn missing_message(self) -> &'static str {
        match self {
            Self::FieldType => "a decimal field carries a decimal policy",
            Self::ParameterType => "a decimal parameter carries a decimal policy",
            Self::OperationReturn => "a decimal operation return carries a decimal policy",
            Self::ConstraintSubject => "a decimal constraint carries a decimal policy",
            Self::AliasTarget => "a decimal alias target carries a decimal policy",
            Self::ReferenceTarget => "a decimal reference target carries a decimal policy",
            Self::SequenceItems => "a decimal sequence item type carries a decimal policy",
            Self::MapValues => "a decimal map value type carries a decimal policy",
            Self::VariantPayload => "a decimal variant payload type carries a decimal policy",
            Self::TuplePosition => "a decimal tuple position type carries a decimal policy",
            Self::OptionInner => "a decimal option inner type carries a decimal policy",
        }
    }
}

struct TypePosition<'a> {
    kind: TypePositionKind,
    identity: &'a str,
    subject: &'a Json,
    pointer: String,
}

impl<'a> Resolved<'a> {
    /// The core kind of the resolved type: the document node's `kind`, or
    /// `"scalar"` for a native type reference.
    pub fn kind(&self) -> &str {
        match self {
            Resolved::Node(node) => node.get("kind").and_then(Json::as_str).unwrap_or(""),
            Resolved::Native(_) => "scalar",
        }
    }

    /// The kernel scalar name: the document node's `scalar` member, or the
    /// native type reference's scalar for a native reference.
    pub fn scalar(&self) -> &str {
        match self {
            Resolved::Node(node) => node.get("scalar").and_then(Json::as_str).unwrap_or(""),
            Resolved::Native(scalar) => scalar,
        }
    }
}

macro_rules! codes {
    ($($name:ident => $code:literal),* $(,)?) => {
        $(
            #[doc = concat!("`", $code, "`.")]
            pub const $name: &str = $code;
        )*
    };
}

codes! {
    INVALID_MULTIPLICITY => "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
    UNIT_ON_NON_SCALAR => "agent-ix.semantic-ir.UNIT_ON_NON_SCALAR",
    UNRESOLVED_TYPE_REF => "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
    UNRESOLVED_ELEMENT_TYPE => "agent-ix.semantic-ir.UNRESOLVED_ELEMENT_TYPE",
    UNRESOLVED_VARIANT_PAYLOAD => "agent-ix.semantic-ir.UNRESOLVED_VARIANT_PAYLOAD",
    UNRESOLVED_POSITION_TYPE => "agent-ix.semantic-ir.UNRESOLVED_POSITION_TYPE",
    INVALID_OPTION_INNER => "agent-ix.semantic-ir.INVALID_OPTION_INNER",
    UNRESOLVED_OPTION_INNER => "agent-ix.semantic-ir.UNRESOLVED_OPTION_INNER",
    INVALID_OPTION_PRESENCE => "agent-ix.semantic-ir.INVALID_OPTION_PRESENCE",
    UNRESOLVED_MAP_KEY => "agent-ix.semantic-ir.UNRESOLVED_MAP_KEY",
    INVALID_MAP_KEY => "agent-ix.semantic-ir.INVALID_MAP_KEY",
    INVALID_MAP_BOUND => "agent-ix.semantic-ir.INVALID_MAP_BOUND",
    UNRESOLVED_OCCURRENCE_DEFINITION => "agent-ix.semantic-ir.UNRESOLVED_OCCURRENCE_DEFINITION",
    ALIAS_CYCLE => "agent-ix.semantic-ir.ALIAS_CYCLE",
    DEPTH_LIMIT_EXCEEDED => "agent-ix.semantic-ir.DEPTH_LIMIT_EXCEEDED",
    DUPLICATE_IDENTITY => "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
    DUPLICATE_FIELD_NAME => "agent-ix.semantic-ir.DUPLICATE_FIELD_NAME",
    DUPLICATE_PARAM => "agent-ix.semantic-ir.DUPLICATE_PARAM",
    DUPLICATE_CLAUSE_ID => "agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID",
    DANGLING_CLAUSE_REF => "agent-ix.semantic-ir.DANGLING_CLAUSE_REF",
    MISSING_SOURCE_SPAN => "agent-ix.semantic-ir.MISSING_SOURCE_SPAN",
    CONSTRAINT_NOT_APPLICABLE => "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
    DECIMAL_POLICY_MISSING => "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING",
    DECIMAL_POLICY_CONFLICT => "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
    INVALID_OPERAND => "agent-ix.semantic-ir.INVALID_OPERAND",
    INVALID_PATTERN => "agent-ix.semantic-ir.INVALID_PATTERN",
    UNRESOLVED_RELATIONSHIP_TARGET => "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET",
    INVALID_RELATIONSHIP_SOURCE => "agent-ix.semantic-ir.INVALID_RELATIONSHIP_SOURCE",
    COMPOSITE_CYCLE => "agent-ix.semantic-ir.COMPOSITE_CYCLE",
    UNRESOLVED_IMPORT => "agent-ix.semantic-ir.UNRESOLVED_IMPORT",
    PACKAGE_CYCLE => "agent-ix.semantic-ir.PACKAGE_CYCLE",
    UNKNOWN_MAPPING_TARGET => "agent-ix.semantic-ir.UNKNOWN_MAPPING_TARGET",
    UNDECLARED_LOSS => "agent-ix.semantic-ir.UNDECLARED_LOSS",
    UNKNOWN_REQUIRED_EXTENSION => "agent-ix.semantic-ir.UNKNOWN_REQUIRED_EXTENSION",
}

/// A resolution kept without borrowing the document: a node is its position
/// among the types.
#[derive(Clone, Copy)]
enum Cached {
    Nothing,
    Native(&'static str),
    Node(usize),
}

/// A policy node that can be recovered without storing a document borrow in
/// the document's interior cache.
#[derive(Clone, Debug, Eq, PartialEq)]
enum PolicyOrigin {
    Feature(String),
    Type(usize),
}

/// The policy information needed by the rules. Keeping only the count and the
/// nearest origin avoids cloning every policy prefix for every alias.
#[derive(Clone, Debug, Default)]
struct DecimalPolicySummary {
    count: usize,
    nearest: Option<PolicyOrigin>,
}

impl DecimalPolicySummary {
    fn prepend(&mut self, origin: Option<PolicyOrigin>) {
        if let Some(origin) = origin {
            self.count += 1;
            self.nearest = Some(origin);
        }
    }

    fn nearest<'a>(&self, document: &Document<'a>) -> Option<&'a Json> {
        match self.nearest.as_ref()? {
            PolicyOrigin::Feature(identity) => document.field_of(identity),
            PolicyOrigin::Type(position) => document.types.get(*position),
        }
    }
}

/// The policy summary for one reference, including a policy carried directly
/// by a composite position such as an operation return.
#[derive(Clone, Copy, Debug, Default)]
struct DecimalPolicies<'a> {
    count: usize,
    nearest: Option<&'a Json>,
}

/// The reading of the document the cross-field rules and the classifier share.
pub struct Document<'a> {
    /// The whole input bundle.
    pub bundle: &'a Json,
    /// The IR document.
    pub ir: &'a Json,
    /// The type definitions, in document order.
    pub types: &'a [Json],
    /// The limits the rules run under.
    pub limits: RuleLimits,
    /// The position of the first type declaring each identity, so a lookup
    /// by identity is one map access however many types the document holds.
    by_identity: HashMap<&'a str, usize>,
    /// Type positions declared with the `alias` construct shape.
    construct_aliases: HashSet<usize>,
    /// The first field or operation parameter declaring each identity, in
    /// document order.
    by_feature: HashMap<&'a str, &'a Json>,
    /// What each identity resolved to, so a chain is walked once however many
    /// fields and constraints name its head.
    resolved: RefCell<HashMap<String, Cached>>,
    /// What each identity makes of a member that holds it (a clock, a
    /// quantity or neither), shared along a chain for the same reason.
    special: RefCell<HashMap<String, Option<Special>>>,
    /// Decimal policies on each identity's resolution suffix.  Alias walks
    /// are shared here so checking every edge in a long chain stays linear.
    decimal_policy_cache: RefCell<HashMap<String, DecimalPolicySummary>>,
}

impl<'a> Document<'a> {
    /// Reads a bundle, when it carries an IR document with a type array.
    ///
    /// `rules::decide` (this module's only caller of `Document::read`, per
    /// `lib.rs::decide`) runs only when the schema layer emitted no
    /// diagnostic, and the schema closes `contractVersion` to `["2.0.0"]`
    /// (fcd#179), so every document reaching this reading already declares
    /// contract 2.0.0 — there is no other live version left to distinguish.
    pub fn read(bundle: &'a Json) -> Option<Document<'a>> {
        Self::read_with(bundle, RuleLimits::default())
    }

    /// [`Document::read`] under `limits`.
    pub fn read_with(bundle: &'a Json, limits: RuleLimits) -> Option<Document<'a>> {
        let ir = bundle.get("ir")?;
        let types = ir.get("types").and_then(Json::as_array).unwrap_or(&[]);
        let mut by_identity = HashMap::with_capacity(types.len());
        for (position, definition) in types.iter().enumerate() {
            if let Some(identity) = definition.get("identity").and_then(Json::as_str) {
                by_identity.entry(identity).or_insert(position);
            }
        }
        let alias_kinds: HashSet<(&str, &str)> = ir
            .get("constructs")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry
                    .get("construct")
                    .and_then(|construct| construct.get("shape"))
                    .and_then(Json::as_str)
                    == Some("alias")
            })
            .filter_map(|entry| {
                let kind = entry.get("kind")?;
                Some((kind.get("module")?.as_str()?, kind.get("name")?.as_str()?))
            })
            .collect();
        let construct_aliases = types
            .iter()
            .enumerate()
            .filter_map(|(position, definition)| {
                let kind = definition.get("kind")?;
                let module = kind.get("module")?.as_str()?;
                let name = kind.get("name")?.as_str()?;
                alias_kinds.contains(&(module, name)).then_some(position)
            })
            .collect();
        let mut by_feature = HashMap::new();
        for definition in types {
            let params = definition
                .get("operations")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .flat_map(|operation| {
                    operation
                        .get("params")
                        .and_then(Json::as_array)
                        .unwrap_or(&[])
                });
            let fields = definition
                .get("fields")
                .and_then(Json::as_array)
                .unwrap_or(&[]);
            for feature in fields.iter().chain(params) {
                if let Some(identity) = feature.get("identity").and_then(Json::as_str) {
                    by_feature.entry(identity).or_insert(feature);
                }
            }
        }
        Some(Document {
            bundle,
            ir,
            types,
            limits,
            by_identity,
            construct_aliases,
            by_feature,
            resolved: RefCell::new(HashMap::new()),
            special: RefCell::new(HashMap::new()),
            decimal_policy_cache: RefCell::new(HashMap::new()),
        })
    }

    /// The position in `types` of the definition an identity names.
    pub(crate) fn by_position(&self, identity: &str) -> Option<usize> {
        self.by_identity.get(identity).copied()
    }

    /// The type definition an identity names.
    pub fn type_of(&self, identity: &str) -> Option<&'a Json> {
        self.by_identity
            .get(identity)
            .and_then(|&position| self.types.get(position))
    }

    /// Whether a type definition is an alias by either the core IR kind or
    /// the declaration-selected construct shape.
    fn is_alias_definition(&self, definition: &Json) -> bool {
        if definition.get("kind").and_then(Json::as_str) == Some("alias") {
            return true;
        }
        let Some(identity) = definition.get("identity").and_then(Json::as_str) else {
            return false;
        };
        self.by_position(identity)
            .is_some_and(|position| self.construct_aliases.contains(&position))
    }

    /// The type declaring the operation an identity names, when the document
    /// declares one (FR-152: an allocation's `sourceElement` may name an
    /// operation of a declared type, in place of the type itself).
    pub fn type_of_operation(&self, identity: &str) -> Option<&'a Json> {
        self.types.iter().find(|definition| {
            definition
                .get("operations")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .any(|operation| operation.get("identity").and_then(Json::as_str) == Some(identity))
        })
    }

    /// The field or param of a record or an operation that declares
    /// `identity`, searched in document order (constraint `appliesTo` may
    /// name one directly, gap 1 of FCD #199/#200: a constrained field keeps
    /// its constraints inline, with no alias node between them).
    fn field_of(&self, identity: &str) -> Option<&'a Json> {
        self.by_feature.get(identity).copied()
    }

    /// The policy nodes crossed while resolving `identity` to its terminal
    /// scalar. `initial` is the owner of a composite type position such as a
    /// sequence's `items` member or an operation return; those positions have
    /// no identity of their own but may carry the policy beside the reference.
    fn decimal_policies_from(
        &self,
        identity: &str,
        initial: Option<&'a Json>,
    ) -> DecimalPolicies<'a> {
        let suffix = self.decimal_policy_suffix(identity);
        let suffix_nearest = suffix.nearest(self);
        let initial = initial.filter(|subject| subject.get("decimal").is_some());
        let duplicate = initial
            .zip(suffix_nearest)
            .is_some_and(|(initial, nearest)| std::ptr::eq(initial, nearest));
        let include_initial = initial.is_some() && !duplicate;
        DecimalPolicies {
            count: suffix.count + usize::from(include_initial),
            nearest: if include_initial {
                initial
            } else {
                suffix_nearest
            },
        }
    }

    /// Returns and memoizes the policy suffix for one identity. Every alias
    /// visited on the way to the terminal scalar is memoized, so checking all
    /// edges in a long chain remains linear. The cached value is a count and
    /// one origin rather than a growing vector, so policy-bearing chains stay
    /// linear in both time and space.
    fn decimal_policy_suffix(&self, identity: &str) -> DecimalPolicySummary {
        if let Some(cached) = self.decimal_policy_cache.borrow().get(identity) {
            return cached.clone();
        }
        let mut path: Vec<(String, Option<PolicyOrigin>)> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut current = identity;
        let mut suffix = DecimalPolicySummary::default();
        loop {
            if let Some(cached) = self.decimal_policy_cache.borrow().get(current) {
                suffix = cached.clone();
                break;
            }
            if native_scalar(current).is_some() || !seen.insert(current) {
                break;
            }
            if let Some(field) = self.field_of(current) {
                let Some(type_ref) = field.get("typeRef").and_then(Json::as_str) else {
                    break;
                };
                path.push((
                    current.to_string(),
                    field.get("decimal").and_then(|_| self.policy_origin(field)),
                ));
                current = type_ref;
                continue;
            }
            let Some(definition) = self.type_of(current) else {
                break;
            };
            if definition.get("kind").and_then(Json::as_str) == Some("alias") {
                let Some(target) = definition.get("target").and_then(Json::as_str) else {
                    break;
                };
                path.push((
                    current.to_string(),
                    definition
                        .get("decimal")
                        .and_then(|_| self.policy_origin(definition)),
                ));
                current = target;
                continue;
            }
            if definition.get("decimal").is_some() {
                suffix.prepend(self.policy_origin(definition));
            }
            break;
        }
        while let Some((name, policy)) = path.pop() {
            suffix.prepend(policy);
            self.decimal_policy_cache
                .borrow_mut()
                .insert(name, suffix.clone());
        }
        self.decimal_policy_cache
            .borrow_mut()
            .insert(identity.to_string(), suffix.clone());
        suffix
    }

    fn policy_origin(&self, node: &'a Json) -> Option<PolicyOrigin> {
        let identity = node.get("identity").and_then(Json::as_str)?;
        if self
            .by_feature
            .get(identity)
            .is_some_and(|feature| std::ptr::eq(*feature, node))
        {
            return Some(PolicyOrigin::Feature(identity.to_string()));
        }
        self.by_identity
            .get(identity)
            .copied()
            .filter(|&position| std::ptr::eq(&self.types[position], node))
            .map(PolicyOrigin::Type)
    }

    fn decimal_policy(&self, identity: &str) -> Option<(u32, u32)> {
        let policy = self
            .decimal_policies_from(identity, None)
            .nearest?
            .get("decimal")?;
        let precision = policy.get("precision").and_then(Json::as_i64)?;
        let scale = policy.get("scale").and_then(Json::as_i64)?;
        if precision < 0 || scale < 0 {
            return None;
        }
        Some((precision as u32, scale as u32))
    }

    /// The pointer to the `decimal` member of `policy`, the nearer of the nodes
    /// a walk passes that carry one: the owner of the position itself, a type
    /// definition, or a field or parameter. `None` when the node is none of
    /// those.
    fn nearer_policy_site(
        &self,
        kind: TypePositionKind,
        pointer: &str,
        owner: &'a Json,
        policy: Option<&'a Json>,
    ) -> Option<String> {
        let policy = policy?;
        if std::ptr::eq(policy, owner) {
            let at = match kind {
                TypePositionKind::FieldType
                | TypePositionKind::ParameterType
                | TypePositionKind::OperationReturn => pointer,
                _ => pointer.rsplit_once('/')?.0,
            };
            return Some(child(at, "decimal"));
        }
        let identity = policy.get("identity").and_then(Json::as_str)?;
        if let Some(&position) = self.by_identity.get(identity) {
            if std::ptr::eq(&self.types[position], policy) {
                return Some(child(&index("/ir/types", position), "decimal"));
            }
        }
        for (position, definition) in self.types.iter().enumerate() {
            let type_at = index("/ir/types", position);
            let members = definition
                .get("fields")
                .and_then(Json::as_array)
                .map(|fields| (child(&type_at, "fields"), fields));
            let operations = definition
                .get("operations")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(member, operation)| {
                    let params = operation.get("params").and_then(Json::as_array)?;
                    Some((
                        child(&index(&child(&type_at, "operations"), member), "params"),
                        params,
                    ))
                });
            for (at, list) in members.into_iter().chain(operations) {
                if let Some(found) = list.iter().position(|node| std::ptr::eq(node, policy)) {
                    return Some(child(&index(&at, found), "decimal"));
                }
            }
        }
        None
    }

    /// Apply the Decimal policy rule to any type reference position. Keeping
    /// this check at the shared edge helper prevents composite positions from
    /// drifting apart as the IR grows.
    #[implements(
        "FR-144-AC-31",
        "FR-144-AC-32",
        "FR-144-AC-33",
        "FR-144-AC-34",
        "FR-144-AC-35"
    )]
    fn check_decimal_position(
        &self,
        kind: TypePositionKind,
        type_ref: Option<&str>,
        owner: &'a Json,
        pointer: String,
        sink: &mut Sink<'_>,
    ) {
        debug_assert!(
            TypePositionKind::ALL.contains(&kind),
            "every type position kind must be in the traversal inventory"
        );
        let Some(type_ref) = type_ref else {
            return;
        };
        let Some(resolved) = self.resolve(type_ref) else {
            return;
        };
        let policies = self.decimal_policies_from(type_ref, Some(owner));
        if resolved.scalar() == "decimal" && policies.count == 0 {
            sink.emit(pointer, DECIMAL_POLICY_MISSING, kind.missing_message());
        } else if resolved.scalar() == "decimal" && policies.count > 1 {
            let site = self
                .nearer_policy_site(kind, &pointer, owner, policies.nearest)
                .unwrap_or(pointer);
            sink.emit(
                site,
                DECIMAL_POLICY_CONFLICT,
                "a decimal resolution walk carries more than one policy",
            );
        }
    }

    /// A member that carries `decimal` applies it only to a decimal subject:
    /// when the walk from its `typeRef` ends at anything but a decimal scalar
    /// the policy raises `DECIMAL_POLICY_CONFLICT` at its own `decimal`. A
    /// walk that resolves to nothing is the reference rules', and a clock or a
    /// quantity field or parameter is the member shape's; an operation result
    /// over the clock raises this conflict and no clock-member code.
    #[implements("FR-144-AC-48", "FR-144-AC-49", "FR-144-AC-53")]
    fn stray_member_decimal(&self, position: &TypePosition<'a>, sink: &mut Sink<'_>) {
        if position.subject.get("decimal").is_none() {
            return;
        }
        // A reference that names a field or parameter resolves to no declared
        // type, and the reference rule reports it.
        if self.field_of(position.identity).is_some() {
            return;
        }
        let result = position.kind == TypePositionKind::OperationReturn;
        let stray = match self.special_of(position.identity) {
            Some(Special::Clock) if result => true,
            Some(_) => return,
            None => match self.resolve(position.identity) {
                Some(resolved) => resolved.scalar() != "decimal",
                None => return,
            },
        };
        if stray {
            sink.emit(
                child(&position.pointer, "decimal"),
                DECIMAL_POLICY_CONFLICT,
                "a decimal policy applies only to a decimal subject",
            );
        }
    }

    /// A type definition that carries `decimal` applies it only to a decimal
    /// subject: a scalar definition of another scalar, a kind that is no
    /// scalar, and an alias whose chain ends at anything but a decimal scalar
    /// raise `DECIMAL_POLICY_CONFLICT` once at the definition's `decimal`,
    /// whether or not a position names it. An alias whose chain ends at nothing,
    /// or whose `target` names a field or parameter, is the alias rule's to
    /// report; an alias over the clock or a unit is a type that is no decimal
    /// scalar.
    #[implements("FR-144-AC-50", "FR-144-AC-51", "FR-144-AC-52")]
    fn stray_type_decimal(&self, sink: &mut Sink<'_>) {
        for (position, definition) in self.types.iter().enumerate() {
            if definition.get("decimal").is_none() {
                continue;
            }
            let stray = if self.is_alias_definition(definition) {
                let Some(target) = definition.get("target").and_then(Json::as_str) else {
                    continue;
                };
                if self.field_of(target).is_some() {
                    continue;
                }
                match self.special_of(target) {
                    Some(Special::Clock | Special::Quantity) => true,
                    None => match self.resolve(target) {
                        Some(resolved) => resolved.scalar() != "decimal",
                        None => continue,
                    },
                }
            } else {
                definition.get("scalar").and_then(Json::as_str) != Some("decimal")
            };
            if stray {
                sink.emit(
                    child(&index("/ir/types", position), "decimal"),
                    DECIMAL_POLICY_CONFLICT,
                    "a decimal policy applies only to a decimal subject",
                );
            }
        }
    }

    /// Visit every type-bearing position in the document exactly once.
    ///
    /// The subject is the node that owns the reference.  It matters for
    /// operation returns, whose policy is carried by the returns object and
    /// therefore cannot be found through `field_of`.  The same traversal is
    /// also used for fields, parameters and inline constraints so a rule does
    /// not acquire a new, incomplete copy for each position kind.
    fn type_positions(&self, mut visit: impl FnMut(TypePosition<'a>)) {
        fn visit_constraints<'a>(
            items: &'a [Json],
            at: &str,
            visit: &mut impl FnMut(TypePosition<'a>),
        ) {
            for (position, constraint) in items.iter().enumerate() {
                let constraint_at = index(at, position);
                if let Some(identity) = constraint.get("appliesTo").and_then(Json::as_str) {
                    visit(TypePosition {
                        kind: TypePositionKind::ConstraintSubject,
                        identity,
                        subject: constraint,
                        pointer: constraint_at.clone(),
                    });
                }
            }
        }

        fn fields<'a>(
            document: &Document<'a>,
            items: &'a [Json],
            at: &str,
            kind: TypePositionKind,
            visit: &mut impl FnMut(TypePosition<'a>),
        ) {
            for (position, field) in items.iter().enumerate() {
                let field_at = index(at, position);
                if let Some(identity) = field.get("typeRef").and_then(Json::as_str) {
                    visit(TypePosition {
                        kind,
                        identity,
                        subject: field,
                        pointer: field_at.clone(),
                    });
                }
                let type_ref = field.get("typeRef").and_then(Json::as_str);
                let special_member =
                    type_ref.is_some_and(|identity| document.special_of(identity).is_some());
                if !special_member {
                    if let Some(items) = field.get("constraints").and_then(Json::as_array) {
                        visit_constraints(items, &child(&field_at, "constraints"), visit);
                    }
                }
            }
        }

        for (position, definition) in self.types.iter().enumerate() {
            let type_at = index("/ir/types", position);
            match definition.get("kind").and_then(Json::as_str) {
                _ if self.is_alias_definition(definition) => {
                    if let Some(identity) = definition.get("target").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::AliasTarget,
                            identity,
                            subject: definition,
                            pointer: child(&type_at, "target"),
                        });
                    }
                }
                Some("reference") => {
                    if let Some(identity) = definition.get("target").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::ReferenceTarget,
                            identity,
                            subject: definition,
                            pointer: child(&type_at, "target"),
                        });
                    }
                }
                Some("sequence") => {
                    if let Some(identity) = definition.get("items").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::SequenceItems,
                            identity,
                            subject: definition,
                            pointer: child(&type_at, "items"),
                        });
                    }
                }
                Some("map") => {
                    if let Some(identity) = definition.get("values").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::MapValues,
                            identity,
                            subject: definition,
                            pointer: child(&type_at, "values"),
                        });
                    }
                }
                Some("option") => {
                    if let Some(identity) = definition.get("inner").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::OptionInner,
                            identity,
                            subject: definition,
                            pointer: child(&type_at, "inner"),
                        });
                    }
                }
                _ => {}
            }

            if let Some(variants) = definition.get("variants").and_then(Json::as_array) {
                let variants_at = child(&type_at, "variants");
                for (member, variant) in variants.iter().enumerate() {
                    if let Some(identity) = variant.get("payloadType").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::VariantPayload,
                            identity,
                            subject: variant,
                            pointer: child(&index(&variants_at, member), "payloadType"),
                        });
                    }
                }
            }
            if let Some(positions) = definition.get("positions").and_then(Json::as_array) {
                let positions_at = child(&type_at, "positions");
                for (member, position) in positions.iter().enumerate() {
                    if let Some(identity) = position.get("typeRef").and_then(Json::as_str) {
                        visit(TypePosition {
                            kind: TypePositionKind::TuplePosition,
                            identity,
                            subject: position,
                            pointer: child(&index(&positions_at, member), "typeRef"),
                        });
                    }
                }
            }
            if let Some(constraints_items) = ir_owned_type_constraints(definition) {
                visit_constraints(
                    constraints_items,
                    &child(&type_at, "constraints"),
                    &mut visit,
                );
            }
            if let Some(fields_items) = definition.get("fields").and_then(Json::as_array) {
                fields(
                    self,
                    fields_items,
                    &child(&type_at, "fields"),
                    TypePositionKind::FieldType,
                    &mut visit,
                );
            }
            if let Some(operations) = definition.get("operations").and_then(Json::as_array) {
                let operations_at = child(&type_at, "operations");
                for (member, operation) in operations.iter().enumerate() {
                    let operation_at = index(&operations_at, member);
                    if let Some(params) = operation.get("params").and_then(Json::as_array) {
                        fields(
                            self,
                            params,
                            &child(&operation_at, "params"),
                            TypePositionKind::ParameterType,
                            &mut visit,
                        );
                    }
                    if let Some(returns) = operation.get("returns") {
                        if let Some(identity) = returns.get("typeRef").and_then(Json::as_str) {
                            visit(TypePosition {
                                kind: TypePositionKind::OperationReturn,
                                identity,
                                subject: returns,
                                pointer: child(&operation_at, "returns"),
                            });
                        }
                    }
                }
            }
        }
    }

    /// What an identity resolves to: a native type reference; a field or
    /// param, through its own `typeRef`; or a document type, through the
    /// alias chain.
    ///
    /// Returns `None` for a chain that does not resolve, closes on itself, or
    /// runs past the declared depth bound; each of those is reported under its
    /// own code by the rule that owns it, not by this resolver.
    pub fn resolve(&self, identity: &str) -> Option<Resolved<'a>> {
        if let Some(known) = self.resolved.borrow().get(identity) {
            return self.restore(*known);
        }
        let mut walked = Vec::new();
        let result = self.resolve_walk(identity, &mut walked);
        // A configured depth limit counts hops from the start of each walk, so
        // only the start's own result is the same for every start.
        let mut cache = self.resolved.borrow_mut();
        if self.limits.alias_depth.is_none() {
            for name in walked {
                cache.insert(name.to_string(), result);
            }
        }
        cache.insert(identity.to_string(), result);
        drop(cache);
        self.restore(result)
    }

    fn restore(&self, cached: Cached) -> Option<Resolved<'a>> {
        match cached {
            Cached::Nothing => None,
            Cached::Native(scalar) => Some(Resolved::Native(scalar)),
            Cached::Node(position) => self.types.get(position).map(Resolved::Node),
        }
    }

    /// The `inner` type reference of the option value type `identity` names,
    /// directly or through an alias chain (FR-148); `None` when it names no
    /// option value type.
    pub fn option_inner(&self, identity: &str) -> Option<&'a str> {
        match self.resolve(identity) {
            Some(Resolved::Node(node))
                if node.get("kind").and_then(Json::as_str) == Some("option") =>
            {
                node.get("inner").and_then(Json::as_str)
            }
            _ => None,
        }
    }

    /// The `Option<T>` a cardinality-one field or parameter is (FR-148,
    /// FSpec FR-154 "Presence and option"): a member of option value type
    /// with presence `required`, or a member of any other type with presence
    /// `optional`, at multiplicity `[1, 1]`, is the same `Option<T>`; the
    /// result names `T` and the spelling that wrote it. A member of a
    /// collection multiplicity, or of no option, is `None`: its option, if
    /// any, wraps or is wrapped by the collection and is read from
    /// [`Document::option_inner`] and the member's own presence.
    pub fn member_option(&self, member: &'a Json) -> Option<MemberOption<'a>> {
        let one = member.get("multiplicity").is_some_and(|multiplicity| {
            multiplicity.get("lower").and_then(Json::as_i64) == Some(1)
                && multiplicity.get("upper").and_then(Json::as_i64) == Some(1)
        });
        let type_ref = member.get("typeRef").and_then(Json::as_str)?;
        if !one {
            return None;
        }
        if let Some(inner) = self.option_inner(type_ref) {
            return Some(MemberOption {
                inner,
                spelling: OptionSpelling::Type,
            });
        }
        (member.get("presence").and_then(Json::as_str) == Some("optional")).then_some(
            MemberOption {
                inner: type_ref,
                spelling: OptionSpelling::Presence,
            },
        )
    }

    /// Whether `identity` is a clock or a well-formed quantity type
    /// reference, or reaches one through aliases or a field's own `typeRef`.
    fn special_of(&self, identity: &str) -> Option<Special> {
        let mut seen = BTreeSet::new();
        let mut walked: Vec<&str> = Vec::new();
        let mut at = identity;
        let found = loop {
            if at == CLOCK_TYPE_REF {
                break Some(Special::Clock);
            }
            if is_quantity_type_ref(at) {
                break Some(Special::Quantity);
            }
            if let Some(known) = self.special.borrow().get(at) {
                break *known;
            }
            if !seen.insert(at) || native_scalar(at).is_some() {
                break None;
            }
            walked.push(at);
            if let Some(field) = self.field_of(at) {
                match field.get("typeRef").and_then(Json::as_str) {
                    Some(next) => at = next,
                    None => break None,
                }
                continue;
            }
            let Some(definition) = self.type_of(at).filter(|d| self.is_alias_definition(d)) else {
                break None;
            };
            match definition.get("target").and_then(Json::as_str) {
                Some(next) => at = next,
                None => break None,
            }
        };
        let mut memo = self.special.borrow_mut();
        for step in walked {
            memo.insert(step.to_string(), found);
        }
        found
    }

    /// One uncached walk; `walked` collects every alias identity it passes,
    /// each of which resolves to the same result as the start.
    fn resolve_walk(&self, identity: &str, walked: &mut Vec<&'a str>) -> Cached {
        let mut seen = BTreeSet::new();
        seen.insert(identity);
        let mut identity = identity;
        // A field's `typeRef` can name another field (gap 1 of FCD
        // #199/#200, via a constraint's `appliesTo`), so two fields whose
        // `typeRef`s name each other would otherwise walk forever; a revisit
        // resolves to nothing, the same as a closed alias chain. `seen` is a
        // `BTreeSet`: membership is the only operation the walk needs.
        loop {
            if identity == CLOCK_TYPE_REF {
                return Cached::Nothing;
            }
            if let Some(scalar) = native_scalar(identity) {
                return Cached::Native(scalar);
            }
            let Some(field) = self.field_of(identity) else {
                break;
            };
            let Some(type_ref) = field.get("typeRef").and_then(Json::as_str) else {
                return Cached::Nothing;
            };
            if !seen.insert(type_ref) {
                return Cached::Nothing;
            }
            identity = type_ref;
        }
        let Some(mut position) = self.by_position(identity) else {
            return Cached::Nothing;
        };
        let mut hops = 0usize;
        loop {
            let Some(current) = self.types.get(position) else {
                return Cached::Nothing;
            };
            let is_core_alias = current.get("kind").and_then(Json::as_str) == Some("alias");
            if !is_core_alias && !self.construct_aliases.contains(&position) {
                return Cached::Node(position);
            }
            let Some(target) = current.get("target").and_then(Json::as_str) else {
                return Cached::Nothing;
            };
            if target == CLOCK_TYPE_REF {
                return Cached::Nothing;
            }
            if let Some(scalar) = native_scalar(target) {
                return Cached::Native(scalar);
            }
            if !seen.insert(target) {
                return Cached::Nothing;
            }
            hops += 1;
            if self.limits.alias_depth.is_some_and(|limit| hops > limit) {
                return Cached::Nothing;
            }
            if self.limits.alias_depth.is_none() {
                if let Some(known) = self.resolved.borrow().get(target) {
                    return *known;
                }
                walked.push(target);
            }
            let Some(next) = self.by_position(target) else {
                return Cached::Nothing;
            };
            position = next;
        }
    }

    /// Every identity the document declares, in document order.
    pub fn declared_identities(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (pointer, _node, identity) in self.identity_declarations() {
            let _ = pointer;
            out.push(identity);
        }
        out
    }

    /// Every identity declaration, as `(pointer to the identity member, node,
    /// identity)`, in document order.
    ///
    /// Derived from `spec/functional/FR-036`: "document-wide identity
    /// uniqueness across types, fields, variants, constraints, relationships,
    /// operations, clauses, and occurrences".
    fn identity_declarations(&self) -> Vec<(String, &'a Json, String)> {
        let mut out: Vec<(String, &'a Json, String)> = Vec::new();
        let mut push = |pointer: String, node: &'a Json| {
            if let Some(identity) = node.get("identity").and_then(Json::as_str) {
                out.push((child(&pointer, "identity"), node, identity.to_string()));
            }
        };
        for (position, definition) in self.types.iter().enumerate() {
            let type_at = index("/ir/types", position);
            push(type_at.clone(), definition);
            for (group, at) in [
                ("constraints", "constraints"),
                ("fields", "fields"),
                ("variants", "variants"),
                ("positions", "positions"),
                ("relationships", "relationships"),
            ] {
                let _ = at;
                if let Some(items) = definition.get(group).and_then(Json::as_array) {
                    let group_at = child(&type_at, group);
                    for (member, item) in items.iter().enumerate() {
                        push(index(&group_at, member), item);
                    }
                }
            }
            if let Some(operations) = definition.get("operations").and_then(Json::as_array) {
                let operations_at = child(&type_at, "operations");
                for (member, operation) in operations.iter().enumerate() {
                    let operation_at = index(&operations_at, member);
                    push(operation_at.clone(), operation);
                    if let Some(params) = operation.get("params").and_then(Json::as_array) {
                        let params_at = child(&operation_at, "params");
                        for (slot, param) in params.iter().enumerate() {
                            push(index(&params_at, slot), param);
                        }
                    }
                }
            }
            for group in ["clauses", "states", "transitions", "steps"] {
                if let Some(items) = definition.get(group).and_then(Json::as_array) {
                    let group_at = child(&type_at, group);
                    for (member, item) in items.iter().enumerate() {
                        push(index(&group_at, member), item);
                    }
                }
            }
        }
        if let Some(populations) = self.ir.get("populations").and_then(Json::as_array) {
            for (position, population) in populations.iter().enumerate() {
                push(index("/ir/populations", position), population);
            }
        }
        if let Some(occurrences) = self.ir.get("occurrences").and_then(Json::as_array) {
            for (position, occurrence) in occurrences.iter().enumerate() {
                push(index("/ir/occurrences", position), occurrence);
            }
        }
        out
    }
}

pub(crate) struct Sink<'a> {
    bundle: &'a Json,
    out: Vec<Located>,
}

impl<'a> Sink<'a> {
    pub(crate) fn emit(&mut self, pointer: String, code: &'static str, message: impl Into<String>) {
        self.out.push(Located {
            owner: owner_for(self.bundle, &pointer),
            locus: locus_for(self.bundle, &pointer),
            code,
            severity: Severity::Error,
            message: message.into(),
            blocking: true,
            pointer,
        });
    }

    /// An `info`, non-blocking diagnostic: the document is accepted.
    pub(crate) fn advise(
        &mut self,
        pointer: String,
        code: &'static str,
        message: impl Into<String>,
    ) {
        self.out.push(Located {
            owner: owner_for(self.bundle, &pointer),
            locus: locus_for(self.bundle, &pointer),
            code,
            severity: Severity::Info,
            message: message.into(),
            blocking: false,
            pointer,
        });
    }
}

/// Decides every cross-field and package-context rule over one input bundle.
pub fn decide(bundle: &Json) -> Vec<Located> {
    decide_with(bundle, RuleLimits::default())
}

/// [`decide`] under `limits`.
pub fn decide_with(bundle: &Json, limits: RuleLimits) -> Vec<Located> {
    decide_in_context(bundle, limits, None, &mut Vec::new())
}

pub(crate) fn decide_in_context(
    bundle: &Json,
    limits: RuleLimits,
    exports: Option<ImportedExports<'_>>,
    suppressions: &mut Vec<Suppression>,
) -> Vec<Located> {
    let mut sink = Sink {
        bundle,
        out: Vec::new(),
    };
    let document = match Document::read_with(bundle, limits) {
        Some(document) => document,
        None => return sink.out,
    };
    exact_numbers(bundle, &mut sink);
    duplicate_identities(&document, &mut sink);
    per_type(&document, exports, suppressions, &mut sink);
    occurrences(&document, &mut sink);
    composite_graph(&document, &mut sink);
    crate::constructs::decide(&document, &mut sink);
    package_context(&document, &mut sink);
    // Two walks that pass the same nearer node name its `decimal` once.
    let mut conflicts = HashSet::new();
    sink.out.retain(|located| {
        located.code != DECIMAL_POLICY_CONFLICT || conflicts.insert(located.pointer.clone())
    });
    sink.out
}

const MAX_EXACT_EXPANSION: i128 = 4096;

/// Refuse to expand an exponent whose canonical spelling would exceed the
/// bounded scanner budget. A non-zero value outside that budget cannot be
/// represented exactly by the JSON number comparison below; zero remains
/// exactly zero regardless of its exponent.
fn expansion_would_exceed_budget(lexeme: &str) -> Option<bool> {
    let unsigned = lexeme.strip_prefix(['-', '+']).unwrap_or(lexeme);
    let Some(at) = unsigned.find(['e', 'E']) else {
        return Some(false);
    };
    let mantissa = &unsigned[..at];
    if mantissa.chars().filter(|ch| *ch != '.').all(|ch| ch == '0') {
        return Some(false);
    }
    // A non-zero mantissa with an exponent outside i128 cannot fit the
    // bounded exact-number scanner. Keep this branch ahead of normalized_number
    // so the lexeme receives the appropriate INEXACT diagnostic rather than
    // silently escaping classification when exponent parsing overflows.
    let exponent = match unsigned[at + 1..].parse::<i128>() {
        Ok(value) => value,
        Err(_) => return Some(true),
    };
    let whole_len = mantissa
        .split_once('.')
        .map_or(mantissa.len(), |(whole, _)| whole.len()) as i128;
    let decimal_at = match whole_len.checked_add(exponent) {
        Some(value) => value,
        // The non-zero mantissa cannot be represented within the bounded
        // scanner once the decimal position itself overflows i64.
        None => return Some(true),
    };
    Some(!(-MAX_EXACT_EXPANSION..=MAX_EXACT_EXPANSION).contains(&decimal_at))
}

fn huge_exponent_is_integer(lexeme: &str) -> bool {
    let unsigned = lexeme.strip_prefix(['-', '+']).unwrap_or(lexeme);
    let Some(at) = unsigned.find(['e', 'E']) else {
        return false;
    };
    let mantissa = &unsigned[..at];
    let fraction_len = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let exponent_text = &unsigned[at + 1..];
    if let Ok(exponent) = exponent_text.parse::<i128>() {
        return exponent >= fraction_len as i128;
    }
    // A positive exponent that does not fit i128 is necessarily larger than
    // the finite fractional part, so the value is still an integer. A negative
    // overflow moves the decimal point farther into the fraction.
    !exponent_text.starts_with('-')
}

fn normalized_number(lexeme: &str) -> Option<(bool, String, bool)> {
    let negative = lexeme.starts_with('-');
    let unsigned = lexeme.strip_prefix(['-', '+']).unwrap_or(lexeme);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], unsigned[at + 1..].parse::<i64>().ok()?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty()
        || fraction.chars().any(|ch| !ch.is_ascii_digit())
        || whole.chars().any(|ch| !ch.is_ascii_digit())
    {
        return None;
    }
    let digits = format!("{whole}{fraction}");
    let decimal_at = (whole.len() as i64).checked_add(exponent)?;
    let zero = digits.chars().all(|ch| ch == '0');
    if zero {
        return Some((false, "0".to_string(), true));
    }
    let (mut integer, mut fraction_out) = if decimal_at <= 0 {
        (
            "0".to_string(),
            format!("{}{}", "0".repeat((-decimal_at) as usize), digits),
        )
    } else if decimal_at as usize >= digits.len() {
        (
            format!(
                "{}{}",
                digits,
                "0".repeat(decimal_at as usize - digits.len())
            ),
            String::new(),
        )
    } else {
        let at = decimal_at as usize;
        (digits[..at].to_string(), digits[at..].to_string())
    };
    while integer.len() > 1 && integer.starts_with('0') {
        integer.remove(0);
    }
    while fraction_out.ends_with('0') {
        fraction_out.pop();
    }
    let canonical = if fraction_out.is_empty() {
        integer
    } else {
        format!("{integer}.{fraction_out}")
    };
    Some((negative && !zero, canonical, fraction_out.is_empty()))
}

fn exact_number_kind(lexeme: &str) -> Option<&'static str> {
    if expansion_would_exceed_budget(lexeme) == Some(true) {
        return Some(if huge_exponent_is_integer(lexeme) {
            INEXACT_INTEGER
        } else {
            INEXACT_NUMBER
        });
    }
    let (negative, normalized, whole) = normalized_number(lexeme)?;
    let digits = normalized
        .split_once('.')
        .map_or_else(|| normalized.clone(), |(head, _)| head.to_string());
    let magnitude = digits.trim_start_matches('0');
    if whole && magnitude.len() > 16
        || (whole && magnitude.len() == 16 && magnitude > "9007199254740992")
    {
        return Some(INEXACT_INTEGER);
    }
    let parsed = lexeme.parse::<f64>().ok()?;
    if !parsed.is_finite() {
        return Some(INEXACT_NUMBER);
    }
    let rendered = crate::number::ecma_number_to_string(parsed);
    let rendered =
        normalized_number(&rendered).map(
            |(negative, value, _)| {
                if negative {
                    format!("-{value}")
                } else {
                    value
                }
            },
        )?;
    let source = if negative {
        format!("-{normalized}")
    } else {
        normalized
    };
    (source != rendered).then_some(INEXACT_NUMBER)
}

fn exact_numbers(bundle: &Json, sink: &mut Sink<'_>) {
    let mut stack = vec![(bundle, String::new())];
    while let Some((value, pointer)) = stack.pop() {
        match value {
            Json::Number(lexeme) => {
                if let Some(code) = exact_number_kind(lexeme) {
                    sink.emit(
                        pointer,
                        code,
                        "the JSON number is not an exact contract number",
                    );
                }
            }
            Json::Array(items) => {
                for (position, item) in items.iter().enumerate().rev() {
                    stack.push((item, index(&pointer, position)));
                }
            }
            Json::Object(members) => {
                for (name, item) in members.iter().rev() {
                    stack.push((item, child(&pointer, name)));
                }
            }
            Json::Null | Json::Bool(_) | Json::Str(_) => {}
        }
    }
}

fn duplicate_identities(document: &Document<'_>, sink: &mut Sink<'_>) {
    let mut seen: HashSet<String> = HashSet::new();
    for (pointer, _node, identity) in document.identity_declarations() {
        if seen.contains(&identity) {
            sink.emit(
                pointer,
                DUPLICATE_IDENTITY,
                "the second declaration of an identity the document already carries",
            );
        } else {
            seen.insert(identity);
        }
    }
}

/// What a type definition's `target` names, which decides where it may resolve.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Alias,
    Reference,
    Relationship,
}

struct ReferenceContext<'a, 'b> {
    exports: Option<ImportedExports<'a>>,
    graph_exports: HashSet<&'a str>,
    local_prefix: Option<String>,
    suppressions: &'b mut Vec<Suppression>,
}

impl ReferenceContext<'_, '_> {
    /// Whether a package graph export, or a selected import, provides the
    /// target of a definition of this kind. An alias target is document-local.
    #[implements("FR-050-AC-19")]
    fn is_provided(&self, reference: &str, kind: TargetKind) -> bool {
        if kind == TargetKind::Alias {
            return false;
        }
        match self.exports {
            None => self.graph_exports.contains(reference),
            Some(ImportedExports::Selected(exports)) => exports.contains(reference),
            Some(ImportedExports::Unknown) => false,
        }
    }

    /// Implements: FR-050-AC-18.
    fn resolves(&mut self, reference: &str, rule: &'static str, declaration: &Json) -> bool {
        match self.exports {
            None => {
                rule == UNRESOLVED_RELATIONSHIP_TARGET
                    && self.is_provided(reference, TargetKind::Relationship)
            }
            Some(ImportedExports::Selected(exports)) => exports.contains(reference),
            Some(ImportedExports::Unknown) => {
                let foreign = self.local_prefix.as_ref().is_some_and(|prefix| {
                    !reference.starts_with(prefix) && !reference.starts_with(NATIVE_PREFIX)
                });
                if foreign {
                    if let Some(identity) = declaration.get("identity").and_then(Json::as_str) {
                        self.suppressions.push(Suppression {
                            rule,
                            identity: identity.to_owned(),
                        });
                    }
                }
                foreign
            }
        }
    }
}

#[implements("FR-028-AC-14")]
#[implements("FR-050-AC-19")]
#[implements("FR-144-AC-46")]
#[implements("FR-157-AC-3", "FR-157-AC-26")]
fn per_type<'a>(
    document: &Document<'a>,
    exports: Option<ImportedExports<'a>>,
    suppressions: &mut Vec<Suppression>,
    sink: &mut Sink<'_>,
) {
    let declared: HashSet<String> = document
        .types
        .iter()
        .filter_map(|definition| definition.get("identity").and_then(Json::as_str))
        .map(str::to_string)
        .collect();
    // The root package is the document's own package: its exports provide no
    // target, as the compiler's resolver collects the provided set from the
    // imported packages alone.
    let root_package = document
        .bundle
        .get("packageGraph")
        .and_then(|graph| graph.get("rootPackage"))
        .and_then(Json::as_str);
    let graph_exports: HashSet<&str> = document
        .bundle
        .get("packageGraph")
        .and_then(|graph| graph.get("packages"))
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter(|package| package.get("identity").and_then(Json::as_str) != root_package)
        .filter_map(|package| package.get("exports").and_then(Json::as_array))
        .flatten()
        .filter_map(Json::as_str)
        .collect();
    let local_prefix = document
        .ir
        .get("package")
        .and_then(|package| package.get("identity"))
        .and_then(Json::as_str)
        .map(|identity| format!("ix://{identity}/"));
    let mut references = ReferenceContext {
        exports,
        graph_exports,
        local_prefix,
        suppressions,
    };

    document.type_positions(|position| {
        let quantity = is_quantity_type_ref(position.identity);
        let member = matches!(
            position.kind,
            TypePositionKind::FieldType
                | TypePositionKind::ParameterType
                | TypePositionKind::OperationReturn
        );
        let special = document.special_of(position.identity);
        if special.is_some() && member && !special_type_ref(position.identity) {
            special_member_shape(
                position.subject,
                &position.pointer,
                special == Some(Special::Clock),
                position.kind == TypePositionKind::OperationReturn,
                sink,
            );
            return;
        }
        if special_type_ref(position.identity) {
            let pointer = match position.kind {
                TypePositionKind::FieldType
                | TypePositionKind::ParameterType
                | TypePositionKind::OperationReturn => child(&position.pointer, "typeRef"),
                TypePositionKind::ConstraintSubject => child(&position.pointer, "appliesTo"),
                _ => position.pointer.clone(),
            };
            if !quantity && position.identity != CLOCK_TYPE_REF {
                sink.emit(
                    pointer,
                    UNRESOLVED_TYPE_REF,
                    "a quantity type reference must be well formed",
                );
            } else if quantity && position.kind == TypePositionKind::ReferenceTarget {
                sink.emit(
                    pointer,
                    UNRESOLVED_TYPE_REF,
                    "a reference names an object and a quantity has no identity",
                );
            }
            if member && (quantity || position.identity == CLOCK_TYPE_REF) {
                special_member_shape(
                    position.subject,
                    &position.pointer,
                    position.identity == CLOCK_TYPE_REF,
                    position.kind == TypePositionKind::OperationReturn,
                    sink,
                );
            }
            return;
        }
        // An alias `target` and an option `inner` start no decimal walk
        // (FR-144): the walk starts are the field, parameter, constraint,
        // items, values, payload, tuple position, returns and reference target
        // positions.
        if !matches!(
            position.kind,
            TypePositionKind::AliasTarget | TypePositionKind::OptionInner
        ) {
            document.check_decimal_position(
                position.kind,
                Some(position.identity),
                position.subject,
                position.pointer,
                sink,
            );
        }
    });
    document.type_positions(|position| {
        if matches!(
            position.kind,
            TypePositionKind::FieldType
                | TypePositionKind::ParameterType
                | TypePositionKind::OperationReturn
        ) {
            document.stray_member_decimal(&position, sink);
        }
    });
    document.stray_type_decimal(sink);
    let mut alias_memo = AliasMemo::new();
    let cycle_members = alias_cycle_members(document);
    for (position, definition) in document.types.iter().enumerate() {
        let type_at = index("/ir/types", position);
        let kind = definition.get("kind").and_then(Json::as_str).unwrap_or("");

        let is_alias = document.is_alias_definition(definition);
        if is_alias || kind == "reference" {
            if let Some(target) = definition.get("target").and_then(Json::as_str) {
                if special_type_ref(target) {
                    // The shared type-position traversal owns these refusals.
                } else if !(resolves(&declared, target)
                    || references.is_provided(
                        target,
                        if is_alias {
                            TargetKind::Alias
                        } else {
                            TargetKind::Reference
                        },
                    ))
                {
                    sink.emit(
                        child(&type_at, "target"),
                        UNRESOLVED_TYPE_REF,
                        format!(
                            "the {} target resolves to no declared type",
                            if is_alias { "alias" } else { kind }
                        ),
                    );
                } else if !is_alias && document.special_of(target) == Some(Special::Quantity) {
                    sink.emit(
                        child(&type_at, "target"),
                        UNRESOLVED_TYPE_REF,
                        "a reference names an object and a quantity has no identity",
                    );
                } else if !is_alias && is_option_type(document, target) {
                    sink.emit(
                        child(&type_at, "target"),
                        UNRESOLVED_TYPE_REF,
                        "a reference names an object and an option value type is not one",
                    );
                } else if is_alias {
                    match walk_alias(document, definition, &mut alias_memo) {
                        // Only an alias that closes the cycle is at fault: one
                        // that merely leads into it raises nothing.
                        Walk::Cycle => {
                            let identity = definition
                                .get("identity")
                                .and_then(Json::as_str)
                                .unwrap_or("");
                            if cycle_members.contains(identity) {
                                sink.emit(
                                    child(&type_at, "target"),
                                    ALIAS_CYCLE,
                                    "the alias chain closes on itself and resolves to no type",
                                );
                            }
                        }
                        Walk::TooDeep => sink.emit(
                            child(&type_at, "target"),
                            DEPTH_LIMIT_EXCEEDED,
                            "alias expansion exceeds the configured depth limit",
                        ),
                        Walk::Resolved => {}
                    }
                }
            }
        }
        if kind == "option" {
            option_inner(document, &declared, definition, &type_at, sink);
        }
        if kind == "sequence" {
            check_element(document, &declared, definition, "items", &type_at, sink);
        }
        if kind == "map" {
            check_element(document, &declared, definition, "values", &type_at, sink);
            map_key(document, &declared, definition, &type_at, sink);
            map_bound(definition, &type_at, sink);
        }
        if let Some(variants) = definition.get("variants").and_then(Json::as_array) {
            let variants_at = child(&type_at, "variants");
            for (member, variant) in variants.iter().enumerate() {
                if let Some(payload) = variant.get("payloadType").and_then(Json::as_str) {
                    let variant_at = index(&variants_at, member);
                    if !special_type_ref(payload) && !resolves(&declared, payload) {
                        sink.emit(
                            child(&variant_at, "payloadType"),
                            UNRESOLVED_VARIANT_PAYLOAD,
                            "the union variant payload type resolves to no declared type",
                        );
                    }
                }
            }
        }
        if let Some(positions) = definition.get("positions").and_then(Json::as_array) {
            let positions_at = child(&type_at, "positions");
            for (member, position) in positions.iter().enumerate() {
                if let Some(type_ref) = position.get("typeRef").and_then(Json::as_str) {
                    if !special_type_ref(type_ref) && !resolves(&declared, type_ref) {
                        sink.emit(
                            child(&index(&positions_at, member), "typeRef"),
                            UNRESOLVED_POSITION_TYPE,
                            "the tuple position type resolves to no declared type",
                        );
                    }
                }
            }
        }
        if let Some(constraints) = ir_owned_type_constraints(definition) {
            let constraints_at = child(&type_at, "constraints");
            for (member, constraint) in constraints.iter().enumerate() {
                constraint_rules(
                    document,
                    constraint,
                    &index(&constraints_at, member),
                    None,
                    sink,
                );
            }
        }
        if let Some(fields) = definition.get("fields").and_then(Json::as_array) {
            let fields_at = child(&type_at, "fields");
            field_rules(
                document,
                &declared,
                fields,
                &fields_at,
                &mut references,
                sink,
            );
            duplicate_names(fields, &fields_at, DUPLICATE_FIELD_NAME, sink);
        }
        if let Some(relationships) = definition.get("relationships").and_then(Json::as_array) {
            let relationships_at = child(&type_at, "relationships");
            for (member, relationship) in relationships.iter().enumerate() {
                let relationship_at = index(&relationships_at, member);
                for end_name in ["sourceEnd", "targetEnd"] {
                    if let Some(end) = relationship.get(end_name) {
                        multiplicity_bounds(end, &child(&relationship_at, end_name), sink);
                    }
                }
                // The target end's `type` is the resolved target (gap 3 of
                // FCD #199/#200); the source end always names this
                // artifact's own type (FCD #199/#200 review finding 9), which
                // this checks directly rather than assuming a producer holds
                // it.
                if let Some(target) = relationship
                    .get("targetEnd")
                    .and_then(|end| end.get("type"))
                    .and_then(Json::as_str)
                {
                    let resolves = declared.contains(target)
                        || references.resolves(
                            target,
                            UNRESOLVED_RELATIONSHIP_TARGET,
                            relationship,
                        );
                    if !resolves {
                        sink.emit(
                            child(&child(&relationship_at, "targetEnd"), "type"),
                            UNRESOLVED_RELATIONSHIP_TARGET,
                            "a relationship target resolves to a document type or a selected package graph export",
                        );
                    }
                }
                if let Some(source) = relationship
                    .get("sourceEnd")
                    .and_then(|end| end.get("type"))
                    .and_then(Json::as_str)
                {
                    if Some(source) != definition.get("identity").and_then(Json::as_str) {
                        sink.emit(
                            child(&child(&relationship_at, "sourceEnd"), "type"),
                            INVALID_RELATIONSHIP_SOURCE,
                            "a relationship's source end names the type declaring it",
                        );
                    }
                }
            }
        }
        let clause_ids: Vec<&str> = definition
            .get("clauses")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|clause| clause.get("clauseId").and_then(Json::as_str))
            .collect();
        if let Some(clauses) = definition.get("clauses").and_then(Json::as_array) {
            let clauses_at = child(&type_at, "clauses");
            let mut seen: Vec<&str> = Vec::new();
            for (member, clause) in clauses.iter().enumerate() {
                let clause_at = index(&clauses_at, member);
                if let Some(clause_id) = clause.get("clauseId").and_then(Json::as_str) {
                    if seen.contains(&clause_id) {
                        sink.emit(
                            child(&clause_at, "clauseId"),
                            DUPLICATE_CLAUSE_ID,
                            "clauseId is unique per type and this is its second declaration",
                        );
                    } else {
                        seen.push(clause_id);
                    }
                }
                let source_originated = clause
                    .get("origin")
                    .map(|origin| origin.has("source"))
                    .unwrap_or(false);
                if source_originated && !clause.has("sourceSpan") {
                    sink.emit(
                        child(&clause_at, "sourceSpan"),
                        MISSING_SOURCE_SPAN,
                        "a source-originated clause carries the span it was read from",
                    );
                }
            }
        }
        if let Some(operations) = definition.get("operations").and_then(Json::as_array) {
            let operations_at = child(&type_at, "operations");
            for (member, operation) in operations.iter().enumerate() {
                let operation_at = index(&operations_at, member);
                if let Some(params) = operation.get("params").and_then(Json::as_array) {
                    let params_at = child(&operation_at, "params");
                    field_rules(
                        document,
                        &declared,
                        params,
                        &params_at,
                        &mut references,
                        sink,
                    );
                    duplicate_names(params, &params_at, DUPLICATE_PARAM, sink);
                }
                if let Some(returns) = operation.get("returns") {
                    if let Some(type_ref) = returns.get("typeRef").and_then(Json::as_str) {
                        if !special_type_ref(type_ref) && !resolves(&declared, type_ref) {
                            sink.emit(
                                child(&child(&operation_at, "returns"), "typeRef"),
                                UNRESOLVED_TYPE_REF,
                                "the operation return type resolves to no declared type",
                            );
                        }
                    }
                }
                if let Some(type_ref) = operation
                    .get("fails")
                    .and_then(|fails| fails.get("typeRef"))
                    .and_then(Json::as_str)
                {
                    if !resolves(&declared, type_ref) {
                        sink.emit(
                            child(&child(&operation_at, "fails"), "typeRef"),
                            UNRESOLVED_TYPE_REF,
                            "the operation failure type resolves to no declared type",
                        );
                    }
                }
                for binding in ["pre", "post"] {
                    let bound = operation.get(binding).and_then(Json::as_array);
                    if let Some(bound) = bound {
                        let binding_at = child(&operation_at, binding);
                        for (slot, clause_id) in bound.iter().enumerate() {
                            if let Some(clause_id) = clause_id.as_str() {
                                if !clause_ids.contains(&clause_id) {
                                    sink.emit(
                                        index(&binding_at, slot),
                                        DANGLING_CLAUSE_REF,
                                        "pre and post bind by clauseId to a clause this type declares",
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Whether `identity` names an option value type, directly or through an
/// alias chain (FR-148).
fn is_option_type(document: &Document<'_>, identity: &str) -> bool {
    matches!(
        document.resolve(identity),
        Some(Resolved::Node(node)) if node.get("kind").and_then(Json::as_str) == Some("option")
    )
}

/// The option value type rules of FR-148 for one definition of kind `option`
/// whose `inner` is a string identity (a non-identity is the schema's): a
/// native name outside the library, `Clock` (directly or through an alias),
/// another option value type (directly, through an alias, or itself) and a
/// node that is no value type are `INVALID_OPTION_INNER`; an identity
/// naming no node is `UNRESOLVED_OPTION_INNER`. Reports at `inner`.
fn option_inner(
    document: &Document<'_>,
    declared: &HashSet<String>,
    definition: &Json,
    type_at: &str,
    sink: &mut Sink<'_>,
) {
    let Some(inner) = definition.get("inner").and_then(Json::as_str) else {
        return;
    };
    let at = child(type_at, "inner");
    if inner.starts_with(NATIVE_PREFIX) && native_scalar(inner).is_none() && inner != CLOCK_TYPE_REF
    {
        sink.emit(
            at,
            INVALID_OPTION_INNER,
            "an option inner names a native value type of the library",
        );
    } else if document.special_of(inner) == Some(Special::Clock) {
        sink.emit(
            at,
            INVALID_OPTION_INNER,
            "an option inner is never a clock: a clock place is optional by presence alone",
        );
    } else if special_type_ref(inner) || native_scalar(inner).is_some() {
        // A quantity or a native scalar: a well-formed unit is admitted and
        // a malformed one is the type-position traversal's.
    } else if !resolves(declared, inner) {
        sink.emit(
            at,
            UNRESOLVED_OPTION_INNER,
            "the option inner resolves to no declared type",
        );
    } else if is_option_type(document, inner) {
        sink.emit(
            at,
            INVALID_OPTION_INNER,
            "an option inner never names an option value type: Option<Option<T>> has no spelling",
        );
    } else if let Some(Resolved::Node(node)) = document.resolve(inner) {
        if matches!(
            crate::constructs::shape_of(document, node),
            Some(Shape::Namespace | Shape::StateMachine | Shape::Interface | Shape::Sequence)
        ) {
            sink.emit(
                at,
                INVALID_OPTION_INNER,
                "an option inner names a value type, not a namespace, state machine, interface or process",
            );
        }
    }
}

/// The native value types a map key may be (FSpec FR-154 "Map types"): each
/// has a total canonical key. `Rational`, `Decimal` and `Clock` have none, and
/// no target checks the days a `Date` key would name.
const KEY_NATIVES: &[&str] = &[
    "Boolean",
    "Integer",
    "Float32",
    "Float64",
    "Text",
    "String",
    "UUID",
    "Timestamp",
    "Bytes",
    "Duration",
    "JsonObject",
];

/// What a map `keys` reference reaches (FSpec FR-154 "Map types").
enum KeyEnd {
    /// A scalar key type.
    Scalar,
    /// A declared type that is no scalar key type, or a native that is none.
    Other,
    /// Names no declared type.
    Unresolved,
}

/// Follows `identity` through its alias chain to the type that decides
/// whether it is a scalar key type: a native name of [`KEY_NATIVES`], a unit,
/// a declared scalar of `integer` or `string`, an enumeration, or a union none
/// of whose cases carries a payload. A closed alias chain is the alias rule's
/// to report and is admitted here.
fn key_end(document: &Document<'_>, declared: &HashSet<String>, identity: &str) -> KeyEnd {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut at = identity;
    loop {
        if is_quantity_type_ref(at) {
            return KeyEnd::Scalar;
        }
        if let Some(name) = at.strip_prefix(NATIVE_PREFIX) {
            return if KEY_NATIVES.contains(&name) {
                KeyEnd::Scalar
            } else {
                KeyEnd::Other
            };
        }
        if !declared.contains(at) {
            // An alias target that names no declared type is the alias
            // rule's to report; only the `keys` identity itself is unresolved.
            return if at == identity {
                KeyEnd::Unresolved
            } else {
                KeyEnd::Scalar
            };
        }
        if !seen.insert(at) {
            return KeyEnd::Scalar;
        }
        let Some(definition) = document.type_of(at) else {
            return KeyEnd::Other;
        };
        if document.is_alias_definition(definition) {
            match definition.get("target").and_then(Json::as_str) {
                Some(next) => {
                    at = next;
                    continue;
                }
                None => return KeyEnd::Scalar,
            }
        }
        let payload_free = || {
            definition
                .get("variants")
                .and_then(Json::as_array)
                .is_some_and(|cases| cases.iter().all(|case| !case.has("payloadType")))
        };
        let scalar_key = match definition.get("kind").and_then(Json::as_str) {
            Some("scalar") => matches!(
                definition.get("scalar").and_then(Json::as_str),
                Some("integer" | "string")
            ),
            Some("enum") => true,
            Some("union") => payload_free(),
            Some(_) => false,
            None => matches!(
                crate::constructs::shape_of(document, definition),
                Some(Shape::Enumeration)
            ),
        };
        return if scalar_key {
            KeyEnd::Scalar
        } else {
            KeyEnd::Other
        };
    }
}

/// The key rules of FSpec FR-154 "Map types" for one map definition whose
/// `keys` is a string identity (a non-identity is the schema's): an identity
/// naming no declared type is `UNRESOLVED_MAP_KEY`; a type that is no scalar
/// key type (a clock or a type holding one, a record, tuple or payload-bearing
/// union, an option, sequence, map or reference, `Rational`, `Decimal`, a
/// namespace, state machine, interface or process) is `INVALID_MAP_KEY`.
/// Reports at `keys`.
fn map_key(
    document: &Document<'_>,
    declared: &HashSet<String>,
    definition: &Json,
    type_at: &str,
    sink: &mut Sink<'_>,
) {
    let Some(keys) = definition.get("keys").and_then(Json::as_str) else {
        return;
    };
    let at = child(type_at, "keys");
    match key_end(document, declared, keys) {
        KeyEnd::Scalar => {}
        KeyEnd::Unresolved => sink.emit(
            at,
            UNRESOLVED_MAP_KEY,
            "the map key resolves to no declared type",
        ),
        KeyEnd::Other => sink.emit(
            at,
            INVALID_MAP_KEY,
            "a map key is a scalar key type with a total canonical key",
        ),
    }
}

/// The bound order rule of FSpec FR-154 "Map types" for one map definition
/// whose `bound` has the schema's shape: `lower` above `upper`, or a `lower`
/// above `0` with no `upper`, is `INVALID_MAP_BOUND`. Reports at `bound`.
fn map_bound(definition: &Json, type_at: &str, sink: &mut Sink<'_>) {
    let Some(bound) = definition.get("bound") else {
        return;
    };
    let Some(lower) = bound.get("lower").and_then(Json::as_i64) else {
        return;
    };
    let unordered = match bound.get("upper") {
        None => lower > 0,
        Some(upper) => upper.as_i64().is_some_and(|upper| lower > upper),
    };
    if unordered {
        sink.emit(
            child(type_at, "bound"),
            INVALID_MAP_BOUND,
            "a map bound has a lower bound at most its upper bound, and a lower bound of 0 when it has no upper bound",
        );
    }
}

fn check_element(
    _document: &Document<'_>,
    declared: &HashSet<String>,
    definition: &Json,
    member: &str,
    type_at: &str,
    sink: &mut Sink<'_>,
) {
    if let Some(element) = definition.get(member).and_then(Json::as_str) {
        if !special_type_ref(element) && !resolves(declared, element) {
            let what = if member == "items" {
                "sequence element"
            } else {
                "map value"
            };
            sink.emit(
                child(type_at, member),
                UNRESOLVED_ELEMENT_TYPE,
                format!("the {what} type resolves to no declared type"),
            );
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walk {
    Resolved,
    Cycle,
    TooDeep,
}

/// What walking from one alias to the end of its chain found, kept per alias
/// so each link is walked once however long the chain is.
#[derive(Debug, Clone, Copy)]
enum Chain {
    /// The chain closes on itself.
    Cycle,
    /// The chain ends after `steps` links; `at_type` is whether it ends at a
    /// declared type that is not an alias (the only end a depth limit applies to).
    Ends { steps: usize, at_type: bool },
}

/// Per-alias results of [`walk_alias`], by identity, shared across a decision.
type AliasMemo<'a> = HashMap<&'a str, Chain>;

/// The identities of the aliases that close a cycle, found in one linear pass
/// over the alias graph, where each alias names at most one next alias.
#[implements("FR-050-AC-30")]
fn alias_cycle_members<'a>(document: &Document<'a>) -> HashSet<&'a str> {
    let mut members = HashSet::new();
    let mut done: HashSet<&'a str> = HashSet::new();
    for start in document.types.iter() {
        if !document.is_alias_definition(start) {
            continue;
        }
        let mut path: Vec<&'a str> = Vec::new();
        let mut at_of: HashMap<&'a str, usize> = HashMap::new();
        let mut current = Some(start);
        while let Some(definition) = current {
            let identity = definition
                .get("identity")
                .and_then(Json::as_str)
                .unwrap_or("");
            if done.contains(identity) {
                break;
            }
            if let Some(&at) = at_of.get(identity) {
                members.extend(path[at..].iter().copied());
                break;
            }
            at_of.insert(identity, path.len());
            path.push(identity);
            current = definition
                .get("target")
                .and_then(Json::as_str)
                .and_then(|target| document.type_of(target))
                .filter(|next| document.is_alias_definition(next));
        }
        done.extend(path);
    }
    members
}

/// Walks an alias chain, detecting a cycle before any configured depth limit
/// applies. The walk is iterative and records every alias it passes, so
/// walking every alias of a chain of `n` links costs `n` steps in all.
fn walk_alias<'a>(document: &Document<'a>, start: &'a Json, memo: &mut AliasMemo<'a>) -> Walk {
    let mut path: Vec<&'a str> = Vec::new();
    let mut on_path: HashSet<&'a str> = HashSet::new();
    let mut current = start;
    let mut chain = loop {
        let identity = current.get("identity").and_then(Json::as_str).unwrap_or("");
        if let Some(known) = memo.get(identity) {
            break *known;
        }
        if !on_path.insert(identity) {
            break Chain::Cycle;
        }
        path.push(identity);
        let Some(target) = current.get("target").and_then(Json::as_str) else {
            path.pop();
            let end = Chain::Ends {
                steps: 0,
                at_type: false,
            };
            memo.insert(identity, end);
            break end;
        };
        match document.type_of(target) {
            None => {
                path.pop();
                let end = Chain::Ends {
                    steps: 1,
                    at_type: false,
                };
                memo.insert(identity, end);
                break end;
            }
            Some(next) if !document.is_alias_definition(next) => {
                path.pop();
                let end = Chain::Ends {
                    steps: 1,
                    at_type: true,
                };
                memo.insert(identity, end);
                break end;
            }
            Some(next) => current = next,
        }
    };
    while let Some(identity) = path.pop() {
        chain = match chain {
            Chain::Cycle => Chain::Cycle,
            Chain::Ends { steps, at_type } => Chain::Ends {
                steps: steps + 1,
                at_type,
            },
        };
        memo.insert(identity, chain);
    }
    match chain {
        Chain::Cycle => Walk::Cycle,
        Chain::Ends {
            steps,
            at_type: true,
        } if document
            .limits
            .alias_depth
            .is_some_and(|limit| steps > limit) =>
        {
            Walk::TooDeep
        }
        Chain::Ends { .. } => Walk::Resolved,
    }
}

fn duplicate_names(items: &[Json], items_at: &str, code: &'static str, sink: &mut Sink<'_>) {
    let mut seen: HashSet<&str> = HashSet::new();
    for (member, item) in items.iter().enumerate() {
        if let Some(name) = item.get("name").and_then(Json::as_str) {
            if seen.contains(&name) {
                let what = if code == DUPLICATE_PARAM {
                    "the second parameter of this operation to carry the name"
                } else {
                    "the second field of this record to carry the name"
                };
                sink.emit(child(&index(items_at, member), "name"), code, what);
            } else {
                seen.insert(name);
            }
        }
    }
}

/// FR-146 special members carry no scalar value, policy, or constraints.
fn special_member_shape(member: &Json, at: &str, clock: bool, result: bool, sink: &mut Sink<'_>) {
    let code = if clock {
        INVALID_CLOCK_MEMBER
    } else {
        INVALID_QUANTITY_MEMBER
    };
    let mut invalid = Vec::new();
    if clock && member.get("nullable").and_then(Json::as_bool) == Some(true) {
        invalid.push("nullable");
    }
    if member
        .get("defaultKind")
        .and_then(Json::as_str)
        .is_some_and(|kind| kind != "none")
    {
        invalid.push("defaultKind");
    }
    for forbidden in ["defaultValue", "unit", "decimal", "textProfile"] {
        // A result over the clock carries `decimal` as any result does: the
        // policy rule reports it (FR-144), the clock-member rule does not.
        if member.has(forbidden) && !(clock && result && forbidden == "decimal") {
            invalid.push(forbidden);
        }
    }
    if member
        .get("constraints")
        .and_then(Json::as_array)
        .is_some_and(|items| !items.is_empty())
    {
        invalid.push("constraints");
    }
    for name in invalid {
        sink.emit(
            child(at, name),
            code,
            "the member does not have the required Clock or quantity shape",
        );
    }
}

#[implements("FR-028-AC-14")]
fn multiplicity_bounds(node: &Json, at: &str, sink: &mut Sink<'_>) {
    let Some(multiplicity) = node.get("multiplicity") else {
        return;
    };
    let lower = multiplicity.get("lower").and_then(Json::as_i64);
    let upper = multiplicity.get("upper").and_then(Json::as_i64);
    if let (Some(lower), Some(upper)) = (lower, upper) {
        if upper < lower {
            sink.emit(
                child(&child(at, "multiplicity"), "upper"),
                INVALID_MULTIPLICITY,
                "the upper bound is below the lower bound",
            );
        }
    }
}

fn field_rules(
    document: &Document<'_>,
    declared: &HashSet<String>,
    fields: &[Json],
    fields_at: &str,
    references: &mut ReferenceContext<'_, '_>,
    sink: &mut Sink<'_>,
) {
    for (member, field) in fields.iter().enumerate() {
        let field_at = index(fields_at, member);
        let type_ref = field.get("typeRef").and_then(Json::as_str);
        if let Some(type_ref) = type_ref {
            if !special_type_ref(type_ref)
                && !resolves(declared, type_ref)
                && !references.resolves(type_ref, UNRESOLVED_TYPE_REF, field)
            {
                sink.emit(
                    child(&field_at, "typeRef"),
                    UNRESOLVED_TYPE_REF,
                    "the field type reference resolves to no declared type",
                );
            }
        }
        multiplicity_bounds(field, &field_at, sink);
        // FR-148: presence `optional` with multiplicity [1, 1] on a field of
        // option value type would be Option<Option<T>>.
        if field.get("presence").and_then(Json::as_str) == Some("optional")
            && document
                .member_option(field)
                .is_some_and(|option| option.spelling == OptionSpelling::Type)
        {
            sink.emit(
                child(&field_at, "presence"),
                INVALID_OPTION_PRESENCE,
                "presence optional on a field of option value type with multiplicity [1, 1] is Option<Option<T>>",
            );
        }
        if type_ref.is_some_and(|identity| document.special_of(identity).is_some()) {
            continue;
        }
        if field.has("unit") {
            // A reference that resolves to nothing is the reference rules' to
            // report, an alias that ends at nothing or in a cycle included.
            let scalar = type_ref
                .map(|identity| {
                    document
                        .resolve(identity)
                        .is_none_or(|resolved| resolved.kind() == "scalar")
                })
                .unwrap_or(false);
            if !scalar {
                sink.emit(
                    child(&field_at, "unit"),
                    UNIT_ON_NON_SCALAR,
                    "a unit is carried only where the type reference resolves to a scalar",
                );
            }
        }
        if field.has("textProfile") {
            // Unresolved references are reported by their own rule; only a
            // reference that resolves to something other than a text scalar
            // is refused here.
            let resolved = type_ref.and_then(|identity| document.resolve(identity));
            let is_text = match resolved {
                Some(Resolved::Native(scalar)) => scalar == "string",
                Some(Resolved::Node(node)) => {
                    node.get("kind").and_then(Json::as_str) == Some("scalar")
                        && node.get("scalar").and_then(Json::as_str) == Some("string")
                }
                None => true,
            };
            if !is_text {
                sink.emit(
                    child(&field_at, "textProfile"),
                    SCHEMA_VIOLATION,
                    "a text profile is carried only where the type reference resolves to a text scalar",
                );
            }
        }
        // A constrained field keeps its constraints inline, with no alias
        // node between them (gap 1 of FCD #199/#200); `Document::resolve`
        // already resolves a field identity directly through `field_of`, so
        // this runs the same applicability/operand/regex checks as a
        // type-level constraint, with the field itself as the subject.
        if let Some(constraints) = field.get("constraints").and_then(Json::as_array) {
            let constraints_at = child(&field_at, "constraints");
            for (member, constraint) in constraints.iter().enumerate() {
                constraint_rules(
                    document,
                    constraint,
                    &index(&constraints_at, member),
                    field.get("identity").and_then(Json::as_str),
                    sink,
                );
            }
        }
        if let (Some(default), Some(type_ref)) = (field.get("defaultValue"), type_ref) {
            if let Some(resolved) = document.resolve(type_ref) {
                validate_default_value(
                    default,
                    resolved.scalar(),
                    field
                        .get("identity")
                        .and_then(Json::as_str)
                        .and_then(|identity| document.decimal_policy(identity)),
                    child(&field_at, "defaultValue"),
                    field,
                    sink,
                );
            }
        }
    }
}

/// The applicability table over the resolved kind.
///
/// Derived from `contracts-v1.md`: the keyword set is closed, "with typed
/// operands per keyword and an applicability table over the resolved kind".
#[implements("FR-029-AC-14")]
fn applies_to(keyword: &str, kind: &str, scalar: &str) -> bool {
    match keyword {
        "min" | "max" | "exclusiveMin" | "exclusiveMax" => {
            kind == "scalar"
                && matches!(
                    scalar,
                    "integer"
                        | "decimal"
                        | "float32"
                        | "float64"
                        | "date"
                        | "datetime"
                        | "duration"
                )
        }
        "minLength" | "maxLength" => kind == "scalar" && matches!(scalar, "string" | "bytes"),
        "pattern" | "format" => kind == "scalar" && scalar == "string",
        "enumValues" | "notEnumValues" => kind == "scalar" && scalar != "any",
        "nonEmpty" => {
            (kind == "scalar" && matches!(scalar, "string" | "bytes"))
                || matches!(kind, "sequence" | "map")
        }
        "unique" => kind == "sequence",
        _ => true,
    }
}

/// A canonical decimal integer: `0`, or an optional `-` and digits with no
/// leading zero. No `+`, no spaces, no `-0`.
///
/// This checks spelling under FR-144-AC-2. The caller checks the operand range.
pub fn is_canonical_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    match digits.as_bytes() {
        [b'0'] => !text.starts_with('-'),
        [first, rest @ ..] => (b'1'..=b'9').contains(first) && rest.iter().all(u8::is_ascii_digit),
        [] => false,
    }
}

fn parse_i128(text: &str) -> Option<i128> {
    if !is_canonical_integer(text) {
        return None;
    }
    text.parse::<i128>().ok()
}

/// A canonical decimal value: no exponent, no trailing fractional zero and no
/// negative zero. Precision and scale limits belong to the Decimal policy
/// reader; this helper checks only the wire spelling.
fn is_canonical_decimal(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    if text.starts_with('-') && unsigned == "0" {
        return false;
    }
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((_, "")) => return false,
        Some(parts) => parts,
        None => (unsigned, ""),
    };
    if whole.is_empty()
        || !whole.chars().all(|ch| ch.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
    {
        return false;
    }
    if fraction.is_empty() {
        return true;
    }
    fraction.chars().all(|ch| ch.is_ascii_digit()) && !fraction.ends_with('0')
}

/// The code of the refusal a value site draws, and `None` when its spelling
/// is the subject's.
#[implements("FR-144-AC-55", "FR-144-AC-56")]
fn value_site_code(
    value: &Json,
    scalar: &str,
    policy: Option<(u32, u32)>,
    default: bool,
) -> Option<&'static str> {
    let code = if scalar == "integer"
        && matches!(value, Json::Str(text) if is_canonical_integer(text) && parse_i128(text).is_none())
    {
        INTEGER_OUTSIDE_I128
    } else if default {
        INVALID_DEFAULT_VALUE
    } else {
        INVALID_OPERAND
    };
    let valid = match scalar {
        "integer" => matches!(value, Json::Str(text) if parse_i128(text).is_some()),
        "decimal" => {
            matches!(value, Json::Str(text) if policy.is_some_and(|policy| decimal_within_policy(text, policy)))
        }
        "float32" => {
            matches!(value, Json::Number(number) if number.parse::<f64>().ok().is_some_and(float32_exact))
        }
        "float64" => {
            matches!(value, Json::Number(number) if number.parse::<f64>().ok().is_some_and(f64::is_finite))
        }
        "boolean" => default || matches!(value, Json::Bool(_)),
        _ => true,
    };
    if valid {
        None
    } else {
        Some(code)
    }
}

#[implements("FR-144-AC-30", "FR-144-AC-36")]
fn validate_value_site(
    value: &Json,
    scalar: &str,
    policy: Option<(u32, u32)>,
    pointer: String,
    default: bool,
    sink: &mut Sink<'_>,
) {
    if let Some(code) = value_site_code(value, scalar, policy, default) {
        sink.emit(
            pointer,
            code,
            "the numeric value is not spelled for its subject scalar",
        );
    }
}

/// A `defaultValue` of `null` is not judged; an element `null` of a collection
/// default is refused; the subject `any` carries any JSON value, so an array on
/// a single-valued member and a `null` element are admitted there.
#[implements("FR-144-AC-62", "FR-144-AC-63", "FR-144-AC-64")]
fn validate_default_value(
    value: &Json,
    scalar: &str,
    policy: Option<(u32, u32)>,
    pointer: String,
    field: &Json,
    sink: &mut Sink<'_>,
) {
    if matches!(value, Json::Null) {
        return;
    }
    let any = scalar == "any";
    let collection = field
        .get("multiplicity")
        .and_then(|multiplicity| multiplicity.get("upper"))
        .is_none_or(|upper| upper.as_i64().is_none_or(|value| value > 1));
    if collection {
        if let Json::Array(items) = value {
            // One defect, one site, at the `defaultValue`: an element outside
            // the `i128` range names that code whatever its position, and any
            // other broken element, a null among them, is an invalid default.
            let codes: Vec<&str> = items
                .iter()
                .filter_map(|item| match item {
                    Json::Null if !any => Some(INVALID_DEFAULT_VALUE),
                    Json::Null => None,
                    _ => value_site_code(item, scalar, policy, true),
                })
                .collect();
            let code = if codes.contains(&INTEGER_OUTSIDE_I128) {
                Some(INTEGER_OUTSIDE_I128)
            } else {
                codes.first().copied()
            };
            if let Some(code) = code {
                sink.emit(
                    pointer,
                    code,
                    "the numeric value is not spelled for its subject scalar",
                );
            }
        } else {
            sink.emit(
                pointer,
                INVALID_DEFAULT_VALUE,
                "a collection default is an array of values for its element scalar",
            );
        }
        return;
    }
    // A member typed by a sequence or tuple holds an array as its one value.
    if matches!(value, Json::Array(_)) && !scalar.is_empty() && !any {
        sink.emit(
            pointer,
            INVALID_DEFAULT_VALUE,
            "a single-valued member's default is not an array",
        );
        return;
    }
    if let Some(code) = value_site_code(value, scalar, policy, true) {
        sink.emit(
            pointer,
            code,
            "the numeric value is not spelled for its subject scalar",
        );
    }
}

fn float32_exact(value: f64) -> bool {
    let narrowed = value as f32;
    narrowed.is_finite() && narrowed as f64 == value
}

fn decimal_within_policy(text: &str, (precision, scale): (u32, u32)) -> bool {
    if !is_canonical_decimal(text) {
        return false;
    }
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let integer_digits = if whole == "0" { 0 } else { whole.len() as u32 };
    integer_digits <= precision.saturating_sub(scale) && fraction.len() as u32 <= scale
}

/// Implements: FR-142-AC-18.
///
/// The schema has already confirmed that the Rational scalar belongs to the
/// value-type meaning. Filament interprets those constraints, including their
/// subjects. Their identities still participate in document-wide uniqueness.
fn ir_owned_type_constraints(definition: &Json) -> Option<&[Json]> {
    if definition.get("scalar").and_then(Json::as_str) == Some("rational") {
        return None;
    }
    definition.get("constraints").and_then(Json::as_array)
}

/// Decides one constraint. `owner` is the identity of the field or parameter
/// whose own list holds it, and `None` for a type definition's list.
#[implements(
    "FR-050-AC-20",
    "FR-050-AC-21",
    "FR-050-AC-23",
    "FR-029-AC-10",
    "FR-029-AC-11",
    "FR-029-AC-12"
)]
fn constraint_rules(
    document: &Document<'_>,
    constraint: &Json,
    constraint_at: &str,
    owner: Option<&str>,
    sink: &mut Sink<'_>,
) {
    let keyword = match constraint.get("keyword").and_then(Json::as_str) {
        Some(keyword) => keyword,
        None => return,
    };
    let applies = constraint.get("appliesTo").and_then(Json::as_str);
    if applies
        .is_some_and(|identity| document.field_of(identity).is_some() && owner != Some(identity))
    {
        sink.emit(
            child(constraint_at, "appliesTo"),
            UNRESOLVED_TYPE_REF,
            "a constraint naming a field or parameter sits in that member's own list",
        );
        return;
    }
    if applies.is_some_and(special_type_ref)
        && applies.and_then(|a| document.special_of(a)).is_none()
    {
        return;
    }
    if applies.is_some_and(|identity| {
        !special_type_ref(identity)
            && native_scalar(identity).is_none()
            && document.field_of(identity).is_none()
            && document.type_of(identity).is_none()
    }) {
        sink.emit(
            child(constraint_at, "appliesTo"),
            UNRESOLVED_TYPE_REF,
            "a constraint subject resolves to a declared type, field, parameter or native type",
        );
        return;
    }
    if let Some(special) = applies.and_then(|identity| document.special_of(identity)) {
        special_constraint(constraint, constraint_at, keyword, special, sink);
        return;
    }
    let resolved = applies.and_then(|identity| document.resolve(identity));
    if let Some(resolved) = resolved {
        // A construct kind decides as `enumeration` when its declared shape
        // is one, and as no core kind otherwise; a native type reference
        // resolves to no document node, so it is always `scalar` (gap 1 of
        // FCD #199/#200).
        let (kind, scalar): (&str, &str) = match resolved {
            Resolved::Node(node) => {
                let scalar = node.get("scalar").and_then(Json::as_str).unwrap_or("");
                let kind = match crate::constructs::shape_of(document, node) {
                    Some(Shape::Enumeration) => "enumeration",
                    // A value type: a construct definition that carries a
                    // `scalar` is decided by that scalar, as a core scalar is.
                    Some(_) if !scalar.is_empty() => "scalar",
                    Some(_) => "construct",
                    None => node.get("kind").and_then(Json::as_str).unwrap_or(""),
                };
                (kind, scalar)
            }
            Resolved::Native(scalar) => ("scalar", scalar),
        };
        // An option value type carries no constraint and none applies to it
        // (FR-148); the table's catch-all admission does not extend to it.
        if kind == "option" || !applies_to(keyword, kind, scalar) {
            sink.emit(
                constraint_at.to_string(),
                CONSTRAINT_NOT_APPLICABLE,
                "the applicability table does not admit this keyword on this resolved kind",
            );
            return;
        }
        if matches!(keyword, "min" | "max" | "exclusiveMin" | "exclusiveMax")
            && matches!(scalar, "integer" | "decimal" | "float32" | "float64")
        {
            let value_at = child(&child(constraint_at, "operands"), "value");
            match constraint.get("operands").and_then(|o| o.get("value")) {
                Some(Json::Number(number))
                    if scalar == "float64"
                        && number.parse::<f64>().ok().is_some_and(f64::is_finite) => {}
                Some(Json::Number(number))
                    if scalar == "float32"
                        && number.parse::<f64>().ok().is_some_and(float32_exact) => {}
                Some(Json::Str(text)) if scalar == "integer" && is_canonical_integer(text) => {
                    if parse_i128(text).is_none() {
                        sink.emit(
                            value_at,
                            INTEGER_OUTSIDE_I128,
                            "the integer value lies outside i128",
                        );
                    }
                }
                Some(Json::Str(text))
                    if scalar == "decimal"
                        && document
                            .decimal_policy(applies.unwrap_or_default())
                            .is_some_and(|policy| decimal_within_policy(text, policy)) => {}
                _ => sink.emit(
                    value_at,
                    INVALID_OPERAND,
                    "a numeric keyword takes an exact string for integer and decimal, or a JSON number for float32 and float64",
                ),
            }
        }
        if matches!(keyword, "min" | "max" | "exclusiveMin" | "exclusiveMax")
            && matches!(scalar, "date" | "datetime" | "duration")
            && !matches!(
                constraint.get("operands").and_then(|o| o.get("value")),
                Some(Json::Str(_))
            )
        {
            sink.emit(
                child(&child(constraint_at, "operands"), "value"),
                INVALID_OPERAND,
                "a date, datetime or duration bound is an ISO 8601 string",
            );
        }
        if matches!(keyword, "enumValues" | "notEnumValues") {
            if let Some(values) = constraint
                .get("operands")
                .and_then(|operands| operands.get("values"))
                .and_then(Json::as_array)
            {
                let values_at = child(&child(constraint_at, "operands"), "values");
                for (position, value) in values.iter().enumerate() {
                    validate_value_site(
                        value,
                        scalar,
                        applies.and_then(|identity| document.decimal_policy(identity)),
                        index(&values_at, position),
                        false,
                        sink,
                    );
                }
            }
        }
    }
    if keyword == "pattern" {
        if let Some(regex) = constraint
            .get("operands")
            .and_then(|operands| operands.get("regex"))
            .and_then(Json::as_str)
        {
            if !regex262::compiles(regex) {
                sink.emit(
                    child(&child(constraint_at, "operands"), "regex"),
                    INVALID_PATTERN,
                    "the regular expression does not compile under the declared dialect",
                );
            }
        }
    }
}

/// A constraint whose subject is a clock or a quantity: `min` and `max` with
/// an exact rational operand (non-negative for a clock), nothing else.
fn special_constraint(
    constraint: &Json,
    constraint_at: &str,
    keyword: &str,
    special: Special,
    sink: &mut Sink<'_>,
) {
    const KEYWORDS: [&str; 12] = [
        "min",
        "max",
        "exclusiveMin",
        "exclusiveMax",
        "minLength",
        "maxLength",
        "pattern",
        "format",
        "enumValues",
        "notEnumValues",
        "nonEmpty",
        "unique",
    ];
    if !KEYWORDS.contains(&keyword) {
        return;
    }
    if !matches!(keyword, "min" | "max") {
        sink.emit(
            child(constraint_at, "keyword"),
            CONSTRAINT_NOT_APPLICABLE,
            "only min and max state a bound on a clock or a quantity",
        );
        return;
    }
    let value_at = child(&child(constraint_at, "operands"), "value");
    let verdict = match constraint.get("operands").and_then(|o| o.get("value")) {
        Some(Json::Str(text)) => crate::unit_graph::rational_operand(text),
        _ => Err(INVALID_OPERAND),
    };
    match verdict {
        Ok(true) if special == Special::Clock => sink.emit(
            value_at,
            INVALID_OPERAND,
            "a clock bound is a non-negative canonical rational",
        ),
        Ok(_) => {}
        Err(code) => sink.emit(
            value_at,
            code,
            "a bound is a canonical rational string within i128",
        ),
    }
}

fn occurrences(document: &Document<'_>, sink: &mut Sink<'_>) {
    let declared: HashSet<&str> = document
        .types
        .iter()
        .filter_map(|definition| definition.get("identity").and_then(Json::as_str))
        .collect();
    if let Some(occurrences) = document.ir.get("occurrences").and_then(Json::as_array) {
        for (position, occurrence) in occurrences.iter().enumerate() {
            if let Some(definition) = occurrence.get("definition").and_then(Json::as_str) {
                if !declared.contains(definition) {
                    sink.emit(
                        child(&index("/ir/occurrences", position), "definition"),
                        UNRESOLVED_OCCURRENCE_DEFINITION,
                        "definitions and occurrences remain separate and an occurrence names a declared definition",
                    );
                }
            }
        }
    }
}

/// Reports the back edge that closes a cycle in the composite relationship
/// graph, which `contracts-v1.md` requires to be acyclic.
///
/// A depth-first walk with an explicit frame stack and a colour per type, so
/// a cycle of any length is found on any thread and each type is entered once.
fn composite_graph(document: &Document<'_>, sink: &mut Sink<'_>) {
    let by_identity = &document.by_identity;
    let mut colour = vec![Colour::White; document.types.len()];
    for start in 0..document.types.len() {
        if colour[start] != Colour::White {
            continue;
        }
        if let Some(found) = composite_walk(document, by_identity, &mut colour, start) {
            sink.emit(
                found,
                COMPOSITE_CYCLE,
                "the composite relationship graph is required to be acyclic",
            );
            return;
        }
    }
}

/// A node's state in a depth-first walk: unvisited, on the walk's path, or
/// finished.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Colour {
    White,
    Grey,
    Black,
}

/// The walk from `start`, returning the pointer of the first back edge.
fn composite_walk(
    document: &Document<'_>,
    by_identity: &HashMap<&str, usize>,
    colour: &mut [Colour],
    start: usize,
) -> Option<String> {
    // Each frame is a type on the path and the next of its relationships to
    // examine.
    let mut path: Vec<(usize, usize)> = vec![(start, 0)];
    colour[start] = Colour::Grey;
    while let Some(&mut (at, ref mut next_relationship)) = path.last_mut() {
        let relationships = document
            .types
            .get(at)
            .and_then(|definition| definition.get("relationships"))
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        let Some(relationship) = relationships.get(*next_relationship) else {
            colour[at] = Colour::Black;
            path.pop();
            continue;
        };
        let member = *next_relationship;
        *next_relationship += 1;
        if relationship.get("composite").and_then(Json::as_bool) != Some(true) {
            continue;
        }
        let Some(target) = relationship
            .get("targetEnd")
            .and_then(|end| end.get("type"))
            .and_then(Json::as_str)
        else {
            continue;
        };
        let Some(&next) = by_identity.get(target) else {
            continue;
        };
        match colour[next] {
            Colour::Grey => {
                let relationships_at = child(&index("/ir/types", at), "relationships");
                return Some(child(
                    &child(&index(&relationships_at, member), "targetEnd"),
                    "type",
                ));
            }
            Colour::White => {
                colour[next] = Colour::Grey;
                path.push((next, 0));
            }
            Colour::Black => {}
        }
    }
    None
}

/// The six package-context rules, each decided only when the bundle supplies
/// the member it needs.
fn package_context(document: &Document<'_>, sink: &mut Sink<'_>) {
    let bundle = document.bundle;
    let manifest = bundle.get("manifest");
    let graph = bundle.get("packageGraph");

    if let (Some(manifest), Some(graph)) = (manifest, graph) {
        let resolved: Vec<&str> = graph
            .get("packages")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|package| package.get("identity").and_then(Json::as_str))
            .collect();
        if let Some(imports) = manifest.get("imports").and_then(Json::as_array) {
            for (position, import) in imports.iter().enumerate() {
                if let Some(identity) = import.get("packageIdentity").and_then(Json::as_str) {
                    if !resolved.contains(&identity) {
                        sink.emit(
                            child(&index("/manifest/imports", position), "packageIdentity"),
                            UNRESOLVED_IMPORT,
                            "the selected package graph does not resolve this import",
                        );
                    }
                }
            }
        }
    }

    if let Some(graph) = graph {
        if let Some(pointer) = package_cycle(graph) {
            sink.emit(
                pointer,
                PACKAGE_CYCLE,
                "package cycles are rejected; recursive type graphs are not package cycles",
            );
        }
    }

    if let Some(mappings) = bundle.get("mappings").and_then(Json::as_array) {
        let declared = document.declared_identities();
        for (position, mapping) in mappings.iter().enumerate() {
            let mapping_at = index("/mappings", position);
            for member in ["sourceType", "targetType"] {
                if let Some(identity) = mapping.get(member).and_then(Json::as_str) {
                    if !declared.iter().any(|known| known == identity) {
                        sink.emit(
                            child(&mapping_at, member),
                            UNKNOWN_MAPPING_TARGET,
                            "a mapping names a semantic identity the document declares",
                        );
                    }
                }
            }
            if let Some(correspondences) = mapping.get("correspondences").and_then(Json::as_array) {
                let correspondences_at = child(&mapping_at, "correspondences");
                for (member, correspondence) in correspondences.iter().enumerate() {
                    if let Some(identity) =
                        correspondence.get("sourceIdentity").and_then(Json::as_str)
                    {
                        if !declared.iter().any(|known| known == identity) {
                            sink.emit(
                                child(&index(&correspondences_at, member), "sourceIdentity"),
                                UNKNOWN_MAPPING_TARGET,
                                "a mapping names a semantic identity the document declares",
                            );
                        }
                    }
                }
            }
        }
    }

    if let Some(manifest) = manifest {
        let exported: Vec<&str> = manifest
            .get("exports")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|export| export.get("typeIdentity").and_then(Json::as_str))
            .collect();
        let omitted: Vec<&str> = bundle
            .get("profile")
            .and_then(|profile| profile.get("allowedOmissions"))
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(Json::as_str)
            .collect();
        for (position, definition) in document.types.iter().enumerate() {
            let entity = definition
                .get("roles")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(Json::as_str)
                .any(|role| role.rsplit(':').next() == Some("entity"));
            if !entity {
                continue;
            }
            let identity = match definition.get("identity").and_then(Json::as_str) {
                Some(identity) => identity,
                None => continue,
            };
            if exported.contains(&identity) || omitted.contains(&identity) {
                continue;
            }
            sink.emit(
                child(&index("/ir/types", position), "identity"),
                UNDECLARED_LOSS,
                "declared loss lists every omitted identity and undeclared loss fails",
            );
        }
    }

    if let Some(policy) = bundle.get("consumerPolicy") {
        if policy.get("unknownExtensions").and_then(Json::as_str) == Some("reject") {
            let listed: Vec<&str> = policy
                .get("exports")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(Json::as_str)
                .collect();
            if let Some(extensions) = document.ir.get("extensions").and_then(Json::as_array) {
                for (position, extension) in extensions.iter().enumerate() {
                    if extension.get("required").and_then(Json::as_bool) != Some(true) {
                        continue;
                    }
                    if let Some(identity) = extension.get("identity").and_then(Json::as_str) {
                        if !listed.contains(&identity) {
                            sink.emit(
                                child(&index("/ir/extensions", position), "identity"),
                                UNKNOWN_REQUIRED_EXTENSION,
                                "the consumer policy rejects unknown extensions and does not list this one",
                            );
                        }
                    }
                }
            }
        }
    }
}

fn package_cycle(graph: &Json) -> Option<String> {
    let packages = graph.get("packages").and_then(Json::as_array)?;
    let mut by_identity: HashMap<&str, usize> = HashMap::with_capacity(packages.len());
    for (position, package) in packages.iter().enumerate() {
        let identity = package.get("identity").and_then(Json::as_str).unwrap_or("");
        by_identity.entry(identity).or_insert(position);
    }
    let mut colour = vec![Colour::White; packages.len()];
    for start in 0..packages.len() {
        if colour[start] != Colour::White {
            continue;
        }
        if let Some(found) = package_walk(packages, &by_identity, &mut colour, start) {
            return Some(found);
        }
    }
    None
}

/// The depth-first walk of the package graph from `start`, over an explicit
/// frame stack, returning the pointer of the first back edge.
fn package_walk(
    packages: &[Json],
    by_identity: &HashMap<&str, usize>,
    colour: &mut [Colour],
    start: usize,
) -> Option<String> {
    let mut path: Vec<(usize, usize)> = vec![(start, 0)];
    colour[start] = Colour::Grey;
    while let Some(&mut (at, ref mut next_dependency)) = path.last_mut() {
        let dependencies = packages
            .get(at)
            .and_then(|package| package.get("imports"))
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        let Some(dependency) = dependencies.get(*next_dependency) else {
            colour[at] = Colour::Black;
            path.pop();
            continue;
        };
        *next_dependency += 1;
        let Some(&next) = dependency.as_str().and_then(|name| by_identity.get(name)) else {
            continue;
        };
        match colour[next] {
            Colour::Grey => {
                return Some(child(&index("/packageGraph/packages", at), "imports"));
            }
            Colour::White => {
                colour[next] = Colour::Grey;
                path.push((next, 0));
            }
            Colour::Black => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        composite_graph, decide, decide_with, exact_number_kind, native_scalar, package_cycle,
        walk_alias, AliasMemo, Document, Resolved, RuleLimits, Sink, TypePositionKind, Walk,
        COMPOSITE_CYCLE, CONSTRAINT_NOT_APPLICABLE, DECIMAL_POLICY_CONFLICT, DEPTH_LIMIT_EXCEEDED,
        INEXACT_INTEGER, INEXACT_NUMBER, NATIVE_PREFIX, NATIVE_SCALARS, UNIT_ON_NON_SCALAR,
        UNRESOLVED_TYPE_REF,
    };
    use crate::json::parse;
    use crate::json::Json;
    use ix_trace_rs::trace;

    #[test]
    fn huge_exponents_are_classified_even_when_the_exponent_exceeds_i128() {
        assert_eq!(
            exact_number_kind("1e170141183460469231731687303715884105728"),
            Some(INEXACT_INTEGER)
        );
        assert_eq!(
            exact_number_kind("1e-170141183460469231731687303715884105728"),
            Some(INEXACT_NUMBER)
        );
        assert_eq!(exact_number_kind("0e9223372036854775807"), None);
    }

    fn type_position_fixture(kind: TypePositionKind) -> Json {
        let definition = match kind {
            TypePositionKind::FieldType => {
                r#"{"identity":"ix://acme/pkg/T","kind":"record","fields":[{"typeRef":"ix://filament/native/Decimal"}]}"#
            }
            TypePositionKind::ParameterType => {
                r#"{"identity":"ix://acme/pkg/T","kind":"record","operations":[{"params":[{"typeRef":"ix://filament/native/Decimal"}]}]}"#
            }
            TypePositionKind::OperationReturn => {
                r#"{"identity":"ix://acme/pkg/T","kind":"record","operations":[{"returns":{"typeRef":"ix://filament/native/Decimal"}}]}"#
            }
            TypePositionKind::ConstraintSubject => {
                r#"{"identity":"ix://acme/pkg/T","kind":"record","constraints":[{"appliesTo":"ix://filament/native/Decimal"}]}"#
            }
            TypePositionKind::AliasTarget => {
                r#"{"identity":"ix://acme/pkg/T","kind":"alias","target":"ix://filament/native/Decimal"}"#
            }
            TypePositionKind::ReferenceTarget => {
                r#"{"identity":"ix://acme/pkg/T","kind":"reference","target":"ix://filament/native/Decimal"}"#
            }
            TypePositionKind::SequenceItems => {
                r#"{"identity":"ix://acme/pkg/T","kind":"sequence","items":"ix://filament/native/Decimal"}"#
            }
            TypePositionKind::MapValues => {
                r#"{"identity":"ix://acme/pkg/T","kind":"map","values":"ix://filament/native/Decimal"}"#
            }
            TypePositionKind::VariantPayload => {
                r#"{"identity":"ix://acme/pkg/T","kind":"union","variants":[{"payloadType":"ix://filament/native/Decimal"}]}"#
            }
            TypePositionKind::TuplePosition => {
                r#"{"identity":"ix://acme/pkg/T","kind":"tuple","positions":[{"typeRef":"ix://filament/native/Decimal"}]}"#
            }
            TypePositionKind::OptionInner => {
                r#"{"identity":"ix://acme/pkg/T","kind":"option","inner":"ix://filament/native/Decimal"}"#
            }
        };
        parse(&format!(r#"{{"ir":{{"types":[{definition}]}}}}"#)).expect("a type position fixture")
    }

    /// The Decimal policy check is generated from the one traversal inventory:
    /// every position kind gets one fixture, and the exhaustive match above
    /// makes adding a kind without adding its coverage a compile error.
    #[test]
    fn tc_1830_every_type_position_kind_is_covered_by_the_shared_traversal() {
        for kind in TypePositionKind::ALL.iter().copied() {
            let bundle = type_position_fixture(kind);
            let document = Document::read(&bundle).expect("an IR document");
            let mut visited = Vec::new();
            document.type_positions(|position| visited.push(position.kind));
            assert_eq!(
                visited,
                [kind],
                "{} was not visited once",
                kind.missing_message()
            );
        }
        assert_eq!(TypePositionKind::ALL.len(), 11);
    }

    /// FR-147-AC-7: a field, an operation parameter and result, an alias
    /// target, a sequence `items`, a map `values`, a reference target and a
    /// variant payload each naming the tuple `Pair` are visited once, and
    /// every position of every tuple is visited as a `TuplePosition`.
    ///
    /// Tracing: TC-1878
    /// ACs: FR-147-AC-7
    #[test]
    fn tc_1878_a_tuple_named_at_every_type_position_is_visited_once() {
        let base = include_str!("../../../fixtures/semantic/v1/tuple-union/tuple-union.json");
        let extra = include_str!("../../../fixtures/semantic/v1/tuple-union/pair-positions.json");
        let mut document = parse(base).expect("base fixture");
        let extra = parse(extra).expect("positions fixture");
        let added = extra.get("types").and_then(Json::as_array).expect("types");
        if let Json::Object(members) = &mut document {
            if let Some((_, Json::Array(types))) = members.iter_mut().find(|(k, _)| k == "types") {
                types.extend(added.iter().cloned());
            }
        }
        let bundle = Json::Object(vec![("ir".to_owned(), document)]);
        let decided = decide(&bundle);
        assert!(decided.is_empty(), "the document is accepted: {decided:?}");
        let document = Document::read(&bundle).expect("an IR document");
        let mut visited: Vec<(TypePositionKind, String)> = Vec::new();
        document
            .type_positions(|position| visited.push((position.kind, position.identity.to_owned())));
        let pair = "ix://acme/shapes/Pair";
        for kind in [
            TypePositionKind::FieldType,
            TypePositionKind::ParameterType,
            TypePositionKind::OperationReturn,
            TypePositionKind::AliasTarget,
            TypePositionKind::SequenceItems,
            TypePositionKind::MapValues,
            TypePositionKind::ReferenceTarget,
            TypePositionKind::VariantPayload,
        ] {
            let seen = visited
                .iter()
                .filter(|(k, identity)| *k == kind && identity == pair)
                .count();
            // Shape.Both and PairPayload.One both carry a Pair payload.
            let expected = if kind == TypePositionKind::VariantPayload {
                2
            } else {
                1
            };
            assert_eq!(seen, expected, "{kind:?} naming Pair");
        }
        // Pair, Swap, Nest and Cell: two positions each.
        let positions = visited
            .iter()
            .filter(|(kind, _)| *kind == TypePositionKind::TuplePosition)
            .count();
        assert_eq!(positions, 8);
    }

    /// Owner ruling (2026-09-19T15:39:32Z) on FCD #199, superseding R2 of the
    /// #199/#200 review round: `FLAGS_ON_NON_COLLECTION` is deleted outright,
    /// not corrected. Every emitted multiplicity carries `ordered`/`unique`,
    /// clamped to `false` at emission when `upper` is at most one — the
    /// reader no longer checks the combination at all, so a document
    /// carrying `ordered`/`unique` `true` alongside a single-valued `upper`
    /// (a shape a producer should never emit, but the reader no longer
    /// polices) is not refused.
    ///
    /// Tracing: TC-1806
    /// ACs: FR-027-AC-8
    #[test]
    fn tc_1806_ordered_and_unique_are_never_refused_by_the_reader() {
        let field = |ordered: bool, unique: bool, upper: i64| {
            format!(
                r#"{{"identity": "ix://acme/pkg/T/f", "name": "f", "typeRef": "ix://filament/native/String", "multiplicity": {{"lower": 0, "upper": {upper}, "ordered": {ordered}, "unique": {unique}}}}}"#
            )
        };
        let wrap = |field: String| {
            parse(&format!(
                r#"{{"ir": {{"contractVersion": "2.0.0", "canonicalization": {{"algorithm": "rfc8785-v1"}}, "types": [{{"identity": "ix://acme/pkg/T", "kind": "record", "fields": [{field}]}}]}}}}"#
            ))
            .expect("a document")
        };

        for (ordered, unique, upper) in [
            (true, false, 1),
            (false, true, 1),
            (false, false, 1),
            (true, true, 5),
        ] {
            let decided = decide(&wrap(field(ordered, unique, upper)));
            assert!(
                decided.is_empty(),
                "ordered={ordered}, unique={unique}, upper={upper} is not refused: {decided:?}"
            );
        }
    }

    /// Finding 2 of the FCD #199/#200 review: `field_rules` runs each of a
    /// field's inline `constraints` through the same `constraint_rules` a
    /// type-level constraint goes through, with the field itself as the
    /// resolved subject (gap 1's field-as-subject shape). Before that fix
    /// this loop did not exist, so an inline constraint's keyword was never
    /// checked against the applicability table; a `min` constraint inline on
    /// a `String` field is the same (kind, keyword) pair FR-093-AC-6 already
    /// covers for a type-scoped subject, so this is the field-inline call
    /// site nothing previously exercised. Deleting the loop at
    /// `field_rules`'s `field.get("constraints")` branch must fail this
    /// test.
    ///
    /// Tracing: TC-1813
    /// ACs: FR-093-AC-6, FR-093-CON-4
    #[test]
    fn tc_1813_an_inline_field_constraint_is_checked_for_applicability() {
        let bundle = parse(
            r#"{
                "ir": {
                    "contractVersion": "2.0.0", "canonicalization": {"algorithm": "rfc8785-v1"},
                    "types": [
                        {
                            "identity": "ix://acme/pkg/T",
                            "kind": "record",
                            "fields": [
                                {
                                    "identity": "ix://acme/pkg/T/f",
                                    "name": "f",
                                    "typeRef": "ix://filament/native/String",
                                    "constraints": [
                                        {
                                            "identity": "ix://acme/pkg/constraint/T-f-min",
                                            "keyword": "min",
                                            "appliesTo": "ix://acme/pkg/T/f",
                                            "operands": {"value": 0},
                                            "diagnosticCode": "agent-ix.acme.T_F_MIN"
                                        }
                                    ]
                                }
                            ]
                        }
                    ]
                }
            }"#,
        )
        .expect("a document");
        let diagnostics = decide(&bundle);
        assert!(
            diagnostics
                .iter()
                .any(|located| located.code == CONSTRAINT_NOT_APPLICABLE),
            "min is inapplicable to a string-valued field, and an inline field \
             constraint's applicability must be checked the same as a type-level \
             constraint's: {diagnostics:?}"
        );
    }

    /// Two fields whose `typeRef`s name each other, with `unit` on one of
    /// them so `field_rules` calls `Document::resolve` on the cycle (FCD
    /// #199/#200 review finding 1): before the fix this recursed through
    /// `field_of` with no bound and overflowed the stack. `decide` must
    /// return, not abort the process, and the cycle must not resolve to a
    /// scalar, so the unit is not judged and the typeRef reports once.
    ///
    /// Tracing: TC-1805
    /// ACs: FR-059-AC-11
    #[test]
    fn tc_1805_a_mutual_field_typeref_cycle_does_not_overflow_the_stack() {
        let bundle = parse(
            r#"{
                "ir": {
                    "contractVersion": "2.0.0", "canonicalization": {"algorithm": "rfc8785-v1"},
                    "types": [
                        {
                            "identity": "ix://acme/pkg/T",
                            "kind": "record",
                            "fields": [
                                {
                                    "identity": "ix://acme/pkg/T/a",
                                    "name": "a",
                                    "typeRef": "ix://acme/pkg/T/b",
                                    "unit": "m"
                                },
                                {
                                    "identity": "ix://acme/pkg/T/b",
                                    "name": "b",
                                    "typeRef": "ix://acme/pkg/T/a"
                                }
                            ]
                        }
                    ]
                }
            }"#,
        )
        .expect("a document");
        let diagnostics = decide(&bundle);
        assert!(
            diagnostics
                .iter()
                .all(|located| located.code != UNIT_ON_NON_SCALAR),
            "a unit on a field whose typeRef closes a cycle is reported by the typeRef alone: {diagnostics:?}"
        );
        assert!(
            diagnostics
                .iter()
                .filter(|located| located.code == UNRESOLVED_TYPE_REF)
                .count()
                == 2,
            "each field's typeRef names another field, not a declared type: {diagnostics:?}"
        );
    }

    /// R3 of the FCD #199/#200 review: this crate's `NATIVE_SCALARS` is one
    /// of four independent copies of the FR-032 kernel scalar library (the
    /// others are the Node IR reader, the JSON-Schema backend and the
    /// rust-serde backend); each is
    /// checked against the canonical `packages/semantic-core/kernel-scalars.json`
    /// rather than against each other, and none is refactored into a shared
    /// module.
    ///
    /// Tracing: TC-1807
    /// ACs: FR-032-AC-3
    #[test]
    fn tc_1807_native_scalars_agrees_with_kernel_scalars_json() {
        let canonical = parse(include_str!(
            "../../../packages/semantic-core/kernel-scalars.json"
        ))
        .expect("kernel-scalars.json parses");
        let scalars = canonical
            .get("scalars")
            .and_then(Json::as_object)
            .expect("kernel-scalars.json carries a scalars object");
        // `Text` is the model document's name (FSpec FR-056), not a kernel
        // scalar, so the library holds every native name but that one.
        assert!(!scalars.iter().any(|(name, _)| name == "Text"));
        assert!(!scalars.iter().any(|(name, _)| name == "Rational"));
        assert_eq!(
            scalars.len() + 2,
            NATIVE_SCALARS.len(),
            "this crate's copy declares the canonical library, Text and Rational"
        );
        for (name, definition) in scalars {
            let canonical_scalar = definition
                .get("irScalar")
                .and_then(Json::as_str)
                .unwrap_or_else(|| panic!("{name} carries no irScalar"));
            let declared = native_scalar(&format!("{NATIVE_PREFIX}{name}"));
            assert_eq!(
                declared,
                Some(canonical_scalar),
                "{name} maps to {canonical_scalar} in kernel-scalars.json"
            );
        }
    }

    /// `ix://filament/native/Rational` resolves to the IR scalar `string`, and
    /// the native name is compared byte for byte (FSL FR-056-AC-43,
    /// FR-146-AC-1). The whole-document verdicts are in
    /// `tests/native_rational.rs`.
    ///
    /// Tracing: TC-1842
    /// ACs: FR-146-AC-1
    #[test]
    fn tc_1842_rational_resolves_to_string_by_exact_name() {
        assert_eq!(
            native_scalar(&format!("{NATIVE_PREFIX}Rational")),
            Some("string")
        );
        assert_eq!(native_scalar(&format!("{NATIVE_PREFIX}rational")), None);
    }

    /// A ring of `count` record types, each carrying one composite
    /// relationship to the next and the last closing the ring on the first,
    /// or, when `closed` is false, an acyclic chain with the last type
    /// relating to nothing.
    fn composite_ring(count: usize, closed: bool) -> Json {
        let mut text = String::from(
            r#"{"ir":{"contractVersion":"2.0.0","canonicalization":{"algorithm":"rfc8785-v1"},"types":["#,
        );
        for position in 0..count {
            if position > 0 {
                text.push(',');
            }
            let relationships = if position + 1 < count || closed {
                let next = (position + 1) % count;
                format!(
                    r#","relationships":[{{"composite":true,"targetEnd":{{"type":"ix://acme/pkg/T{next}"}}}}]"#
                )
            } else {
                String::new()
            };
            text.push_str(&format!(
                r#"{{"identity":"ix://acme/pkg/T{position}","kind":"record"{relationships}}}"#
            ));
        }
        text.push_str("]}}");
        parse(&text).expect("a document")
    }

    /// Runs `check` on a 512 KiB thread, a stack a recursion that grows with
    /// the cycle's length would overflow.
    fn on_a_small_stack(check: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(check)
            .expect("spawn a 512 KiB thread")
            .join()
            .expect("the cycle walk must not overflow a 512 KiB stack");
    }

    /// The composite cycle codes `composite_graph` emits over `bundle`.
    fn composite_cycles(bundle: &Json) -> usize {
        let document = Document::read(bundle).expect("an IR document");
        let mut sink = Sink {
            bundle,
            out: Vec::new(),
        };
        composite_graph(&document, &mut sink);
        sink.out
            .iter()
            .filter(|located| located.code == COMPOSITE_CYCLE)
            .count()
    }

    /// A composite cycle is reported whatever its length: a ring longer than
    /// the 256 types an old depth bound allowed went unreported.
    ///
    /// Tracing: TC-1821
    /// ACs: FR-059-AC-19
    #[test]
    fn tc_1821_a_composite_cycle_of_300_types_is_reported() {
        let bundle = composite_ring(300, true);
        let diagnostics = decide(&bundle);
        assert_eq!(
            diagnostics
                .iter()
                .filter(|located| located.code == COMPOSITE_CYCLE)
                .count(),
            1,
            "{diagnostics:?}"
        );
        assert_eq!(composite_cycles(&composite_ring(300, false)), 0);
    }

    /// Tracing: TC-1821
    /// ACs: FR-059-AC-19
    #[test]
    fn tc_1821_a_composite_cycle_of_100000_types_is_reported_on_a_small_stack() {
        on_a_small_stack(|| {
            assert_eq!(composite_cycles(&composite_ring(100_000, true)), 1);
            assert_eq!(composite_cycles(&composite_ring(100_000, false)), 0);
        });
    }

    fn package_ring(count: usize, closed: bool) -> Json {
        let mut text = String::from(r#"{"packages":["#);
        for position in 0..count {
            if position > 0 {
                text.push(',');
            }
            let imports = if position + 1 < count || closed {
                format!(r#""ix://acme/pkg{}""#, (position + 1) % count)
            } else {
                String::new()
            };
            text.push_str(&format!(
                r#"{{"identity":"ix://acme/pkg{position}","imports":[{imports}]}}"#
            ));
        }
        text.push_str("]}");
        parse(&text).expect("a lock")
    }

    /// Tracing: TC-1821
    /// ACs: FR-059-AC-19
    #[test]
    fn tc_1821_a_package_cycle_of_any_length_is_reported() {
        assert!(package_cycle(&package_ring(300, true)).is_some());
        assert!(package_cycle(&package_ring(300, false)).is_none());
        on_a_small_stack(|| {
            assert!(package_cycle(&package_ring(100_000, true)).is_some());
            assert!(package_cycle(&package_ring(100_000, false)).is_none());
        });
    }

    /// `count` alias types, each naming the next, the last naming a record,
    /// so the chain is acyclic and `count` links long.
    fn alias_chain(count: usize) -> Json {
        let mut text = String::from(
            r#"{"ir":{"contractVersion":"2.0.0","canonicalization":{"algorithm":"rfc8785-v1"},"types":["#,
        );
        for position in 0..count {
            if position > 0 {
                text.push(',');
            }
            let target = if position + 1 < count {
                format!("ix://acme/pkg/A{}", position + 1)
            } else {
                "ix://acme/pkg/Leaf".to_string()
            };
            text.push_str(&format!(
                r#"{{"identity":"ix://acme/pkg/A{position}","kind":"alias","target":"{target}"}}"#
            ));
        }
        text.push_str(r#",{"identity":"ix://acme/pkg/Leaf","kind":"record"}]}}"#);
        parse(&text).expect("a document")
    }

    /// `count` aliases, each carrying a Decimal policy and naming the next,
    /// so a policy walk must retain conflict semantics without copying every
    /// growing suffix for every alias.
    fn decimal_policy_alias_chain(count: usize) -> Json {
        let mut text = String::from(
            r#"{"ir":{"contractVersion":"2.0.0","canonicalization":{"algorithm":"rfc8785-v1"},"types":["#,
        );
        for position in 0..count {
            if position > 0 {
                text.push(',');
            }
            let target = if position + 1 < count {
                format!("ix://acme/pkg/A{}", position + 1)
            } else {
                "ix://filament/native/Decimal".to_string()
            };
            text.push_str(&format!(
                r#"{{"identity":"ix://acme/pkg/A{position}","kind":"alias","target":"{target}","decimal":{{"precision":18,"scale":2}}}}"#
            ));
        }
        text.push_str("]}}\n");
        parse(&text).expect("a document")
    }

    /// A 100,000-link policy-bearing alias chain stays linear when the shared
    /// type-position traversal checks every edge and preserves each conflict.
    #[test]
    fn tc_1821_decimal_policy_alias_chain_is_linear() {
        const COUNT: usize = 100_000;
        let bundle = decimal_policy_alias_chain(COUNT);
        let document = Document::read(&bundle).expect("an IR document");
        let mut sink = Sink {
            bundle: &bundle,
            out: Vec::new(),
        };
        let started = std::time::Instant::now();
        document.type_positions(|position| {
            document.check_decimal_position(
                position.kind,
                Some(position.identity),
                position.subject,
                position.pointer,
                &mut sink,
            );
        });
        assert_eq!(
            sink.out
                .iter()
                .filter(|located| located.code == DECIMAL_POLICY_CONFLICT)
                .count(),
            COUNT - 1
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(60));
    }

    /// An acyclic alias chain of any length resolves and walks without a
    /// depth report unless the caller configures a depth limit, and a
    /// configured limit reports exactly the chains past it.
    ///
    /// Tracing: TC-1821
    /// ACs: FR-059-AC-20
    #[test]
    fn tc_1821_an_alias_chain_resolves_at_any_length_unless_a_limit_is_configured() {
        on_a_small_stack(|| {
            let bundle = alias_chain(100_000);
            let document = Document::read(&bundle).expect("an IR document");
            let first = document.types.first().expect("a first alias");
            assert!(matches!(
                document.resolve("ix://acme/pkg/A0"),
                Some(Resolved::Node(_))
            ));
            assert!(matches!(
                walk_alias(&document, first, &mut AliasMemo::new()),
                Walk::Resolved
            ));
            let limited = Document::read_with(
                &bundle,
                RuleLimits {
                    alias_depth: Some(256),
                },
            )
            .expect("an IR document");
            assert!(limited.resolve("ix://acme/pkg/A0").is_none());
            assert!(matches!(
                walk_alias(&limited, first, &mut AliasMemo::new()),
                Walk::TooDeep
            ));
        });
        let bundle = alias_chain(300);
        let default = decide(&bundle);
        assert!(
            default
                .iter()
                .all(|located| located.code != DEPTH_LIMIT_EXCEEDED),
            "{default:?}"
        );
        let configured = decide_with(
            &bundle,
            RuleLimits {
                alias_depth: Some(256),
            },
        );
        assert!(
            configured
                .iter()
                .any(|located| located.code == DEPTH_LIMIT_EXCEEDED),
            "{configured:?}"
        );
    }

    /// A constraint whose `appliesTo` names a field or parameter is decided
    /// only in that member's own list; anywhere else it is refused at its
    /// `appliesTo`, while a type list may still name another type.
    #[test]
    #[trace("TC-2060", "TC-2090", "FR-050-AC-20", "FR-050-AC-21", "FR-050-AC-23")]
    fn a_constraint_naming_a_member_belongs_in_that_members_own_list() {
        const F: &str = "ix://acme/pkg/T/f";
        const G: &str = "ix://acme/pkg/T/g";
        const P: &str = "ix://acme/pkg/T/op/p";
        const U: &str = "ix://acme/pkg/U";
        const A: &str = "ix://acme/pkg/A";
        const UNIT: &str = "ix://filament/unit/ms";
        const MISSING: &str = "ix://acme/pkg/Nope";
        let constraint = |applies: &str| {
            let (keyword, operand) = if applies == UNIT {
                ("min", r#""1""#)
            } else {
                ("maxLength", "5")
            };
            format!(
                r#"{{"identity":"ix://acme/pkg/c/{n}","keyword":"{keyword}","appliesTo":"{applies}","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.acme.C"}}"#,
                n = applies.replace([':', '/'], "-")
            )
        };
        let list = |applies: &[&str]| {
            applies
                .iter()
                .map(|identity| constraint(identity))
                .collect::<Vec<_>>()
                .join(",")
        };
        let refused = UNRESOLVED_TYPE_REF;
        // (name, type list, f's list, g's list, p's list, expected (code, pointer))
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            &'a [&'a str],
            &'a [&'a str],
            &'a [&'a str],
            &'a [(&'a str, &'a str)],
        );
        let table: &[Case] = &[
            ("a field's own list naming it", &[], &[F], &[], &[], &[]),
            (
                "the type list naming its field",
                &[F],
                &[],
                &[],
                &[],
                &[(refused, "/ir/types/0/constraints/0/appliesTo")],
            ),
            (
                "a field's list naming a sibling field",
                &[],
                &[G],
                &[],
                &[],
                &[(refused, "/ir/types/0/fields/0/constraints/0/appliesTo")],
            ),
            ("a parameter's own list naming it", &[], &[], &[], &[P], &[]),
            (
                "the type list naming a parameter",
                &[P],
                &[],
                &[],
                &[],
                &[(refused, "/ir/types/0/constraints/0/appliesTo")],
            ),
            (
                "a field's list naming a parameter",
                &[],
                &[P],
                &[],
                &[],
                &[(refused, "/ir/types/0/fields/0/constraints/0/appliesTo")],
            ),
            (
                "the type list naming another type",
                &[U],
                &[],
                &[],
                &[],
                &[],
            ),
            ("a field's list naming a type", &[], &[U], &[], &[], &[]),
            ("the type list naming an alias", &[A], &[], &[], &[], &[]),
            ("the type list naming a unit", &[UNIT], &[], &[], &[], &[]),
            (
                "the type list naming a missing type",
                &[MISSING],
                &[],
                &[],
                &[],
                &[(refused, "/ir/types/0/constraints/0/appliesTo")],
            ),
            (
                "a field's list naming a missing type",
                &[],
                &[MISSING],
                &[],
                &[],
                &[(refused, "/ir/types/0/fields/0/constraints/0/appliesTo")],
            ),
        ];
        for (name, type_list, f_list, g_list, p_list, expected) in table {
            let bundle = parse(&format!(
                r#"{{"ir":{{"contractVersion":"2.0.0","canonicalization":{{"algorithm":"rfc8785-v1"}},"types":[
                    {{"identity":"ix://acme/pkg/T","kind":"record","constraints":[{}],
                      "fields":[
                        {{"identity":"{F}","name":"f","typeRef":"ix://filament/native/String","constraints":[{}]}},
                        {{"identity":"{G}","name":"g","typeRef":"ix://filament/native/String","constraints":[{}]}}],
                      "operations":[{{"identity":"ix://acme/pkg/T/op","name":"op","params":[
                        {{"identity":"{P}","name":"p","typeRef":"ix://filament/native/String","constraints":[{}]}}]}}]}},
                    {{"identity":"{U}","kind":"scalar","scalar":"string"}},
                    {{"identity":"{A}","kind":"alias","target":"{U}"}}]}}}}"#,
                list(type_list),
                list(f_list),
                list(g_list),
                list(p_list),
            ))
            .expect("a document");
            let found: Vec<(&str, String)> = decide(&bundle)
                .iter()
                .map(|located| (located.code, located.pointer.clone()))
                .collect();
            let expected: Vec<(&str, String)> = expected
                .iter()
                .map(|(code, pointer)| (*code, (*pointer).to_string()))
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// A decimal bound or enumerated value is a canonical decimal string: a
    /// point with no fraction digits after it is not one.
    #[test]
    #[trace("TC-2091", "FR-050-AC-24")]
    fn a_decimal_operand_is_a_canonical_decimal_string() {
        const BOUND: &str = "/ir/types/0/fields/0/constraints/0/operands/value";
        const VALUE: &str = "/ir/types/0/fields/0/constraints/0/operands/values/0";
        let refused = "agent-ix.semantic-ir.INVALID_OPERAND";
        // (name, keyword, operands, expected (code, pointer))
        type Row<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, &'a str)]);
        let table: &[Row] = &[
            ("a bound", "min", r#""value":"1.5""#, &[]),
            (
                "a bound with a bare point",
                "min",
                r#""value":"1.""#,
                &[(refused, BOUND)],
            ),
            (
                "an enumerated value",
                "enumValues",
                r#""values":["1.5"]"#,
                &[],
            ),
            (
                "an enumerated value with a bare point",
                "enumValues",
                r#""values":["1."]"#,
                &[(refused, VALUE)],
            ),
        ];
        for (name, keyword, operands, expected) in table {
            let bundle = parse(&format!(
                r#"{{"ir":{{"contractVersion":"2.0.0","canonicalization":{{"algorithm":"rfc8785-v1"}},"types":[
                    {{"identity":"ix://acme/pkg/T","kind":"record","fields":[
                      {{"identity":"ix://acme/pkg/T/f","name":"f","typeRef":"ix://filament/native/Decimal","decimal":{{"precision":10,"scale":2}},"constraints":[
                        {{"identity":"ix://acme/pkg/c","keyword":"{keyword}","appliesTo":"ix://acme/pkg/T/f","operands":{{{operands}}},"diagnosticCode":"agent-ix.acme.C"}}]}}]}}]}}}}"#
            ))
            .expect("a document");
            let found: Vec<(&str, String)> = decide(&bundle)
                .iter()
                .map(|located| (located.code, located.pointer.clone()))
                .collect();
            let expected: Vec<(&str, String)> = expected
                .iter()
                .map(|(code, pointer)| (*code, (*pointer).to_string()))
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// An enumerated integer outside i128 raises INTEGER_OUTSIDE_I128 at the
    /// value; a non-canonical one is an invalid operand.
    #[test]
    #[trace("TC-2145", "FR-144-AC-30")]
    fn an_enumerated_integer_outside_i128_raises_integer_outside_i128() {
        const VALUE: &str = "/ir/types/0/fields/0/constraints/0/operands/values/0";
        let table = [
            (
                r#"["170141183460469231731687303715884105728"]"#,
                "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128",
            ),
            (r#"["01"]"#, "agent-ix.semantic-ir.INVALID_OPERAND"),
        ];
        for (values, code) in table {
            let bundle = parse(&format!(
                r#"{{"ir":{{"contractVersion":"2.0.0","canonicalization":{{"algorithm":"rfc8785-v1"}},"types":[
                    {{"identity":"ix://acme/pkg/T","kind":"record","fields":[
                      {{"identity":"ix://acme/pkg/T/f","name":"f","typeRef":"ix://filament/native/Integer","constraints":[
                        {{"identity":"ix://acme/pkg/c","keyword":"enumValues","appliesTo":"ix://acme/pkg/T/f","operands":{{"values":{values}}},"diagnosticCode":"agent-ix.acme.C"}}]}}]}}]}}}}"#
            ))
            .expect("a document");
            let found: Vec<(&str, String)> = decide(&bundle)
                .iter()
                .map(|located| (located.code, located.pointer.clone()))
                .collect();
            assert_eq!(found, [(code, VALUE.to_owned())], "{values}");
        }
    }
}
