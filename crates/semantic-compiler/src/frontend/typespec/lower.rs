//! Semantic IR lowering over the checked TypeSpec graph.

use super::{
    check,
    identity::{inhabits_package, plan_identities, IdentityFinding, IdentityPlan},
    indexer_kind, integer_width, member_shape, CheckedValue, CheckerDiagnostic, CheckerError,
    CheckerLimits, CheckerRequest, Decorator, Node, Packet, Severity, Span,
};
use crate::{
    package_files::PackageFileError,
    package_resolve::{ResolvedPackages, SelectedProfile},
    read_ir_with_limits, ImportedExports, IrLimits, ReadIr,
};
use agent_ix_extraction_frontend::{
    bundle::{load_constructs, Construct, ConstructKind},
    document::construct_entry,
    identity::alias_display_name,
    lower::{diagnostic_code, screaming},
    slug, PackageIdentity,
};
use agent_ix_semantic_ir::{diag::Located, json::JsonError};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

mod behavior;
mod state_machine;

const DECORATORS: &str = "AgentIx.Semantic.Decorators";
const UNSUPPORTED: &str = "agent-ix.compiler.UNSUPPORTED_DECLARATION";
const INVALID_ARGUMENT: &str = "agent-ix.compiler.INVALID_DECORATOR_ARGUMENT";

/// A located refusal of an authored TypeSpec statement or application.
#[derive(Debug)]
pub struct Finding {
    /// Stable compiler diagnostic code.
    pub code: &'static str,
    /// Authored location, when available.
    pub span: Option<Span>,
    /// Earlier applications of a decorator that must be unique.
    pub related: Vec<Span>,
    /// The refused declaration or argument.
    pub message: String,
}

/// A native TypeSpec phase could not produce an admitted IR document.
#[derive(Debug)]
pub enum CompileError {
    /// Package and source inventory refused an input.
    Source(PackageFileError),
    /// The selected package or entrypoint did not name a known input.
    Request(&'static str),
    /// The approved checker did not provide an admitted packet.
    Checker(CheckerError),
    /// TypeSpec itself reported an error.
    TypeSpec(Vec<CheckerDiagnostic>),
    /// Authored or synthesized identity claims conflicted.
    Identity(Vec<IdentityFinding>),
    /// One or more declarations could not be lowered.
    Lowering(Vec<Finding>),
    /// The compiler exceeded its bounds while admitting the resulting IR.
    Parse(JsonError),
    /// The published IR reader refused the output.
    Admission(Vec<Located>),
}

/// Runs the pinned TypeSpec checker over the selected package and lowers its graph.
///
/// The root entrypoint must be present in the package's declared source inventory.
#[implements("FR-046-AC-21")]
pub fn compile(
    graph: &ResolvedPackages,
    profile: Option<&SelectedProfile>,
    entrypoint: &Path,
    limits: IrLimits,
) -> Result<ReadIr, CompileError> {
    compile_with_modules(graph, profile, entrypoint, limits, &[])
}

/// Compile TypeSpec with explicit module roots for module-declared constructs.
#[implements("FR-052-AC-22")]
pub fn compile_with_modules(
    graph: &ResolvedPackages,
    profile: Option<&SelectedProfile>,
    entrypoint: &Path,
    limits: IrLimits,
    module_roots: &[&Path],
) -> Result<ReadIr, CompileError> {
    let root = graph
        .packages
        .get(graph.root)
        .ok_or(CompileError::Request("selected package has no root"))?;
    let files = root.source_files().map_err(CompileError::Source)?;
    if !files.iter().any(|source| source == entrypoint) {
        return Err(CompileError::Request(
            "entrypoint is outside the declared package source inventory",
        ));
    }
    let imports = graph
        .packages
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != graph.root)
        .map(|(_, package)| package.files.root().to_path_buf())
        .collect();
    let packet = check(&CheckerRequest {
        root: root.files.root().to_path_buf(),
        imports,
        entrypoint: entrypoint.to_path_buf(),
        limits: CheckerLimits {
            max_input_bytes: limits.max_input_bytes,
            max_nodes: limits.max_nodes,
            ..CheckerLimits::default()
        },
    })
    .map_err(CompileError::Checker)?;
    if packet
        .diagnostics
        .iter()
        .any(|finding| finding.severity == Severity::Error)
    {
        return Err(CompileError::TypeSpec(packet.diagnostics));
    }
    lower(&packet, graph, profile, limits, module_roots)
}

fn lower(
    packet: &Packet,
    graph: &ResolvedPackages,
    profile: Option<&SelectedProfile>,
    limits: IrLimits,
    module_roots: &[&Path],
) -> Result<ReadIr, CompileError> {
    let root = graph
        .packages
        .get(graph.root)
        .ok_or(CompileError::Request("selected package has no root"))?;
    let (org, name) = root
        .identity
        .split_once('/')
        .ok_or(CompileError::Request("invalid selected package identity"))?;
    let package = PackageIdentity::new(org, name);
    let plan = plan_identities(packet, &package).map_err(CompileError::Identity)?;
    let source = format!("ix://{}/source/typespec", root.identity);
    let constructs = if module_roots.is_empty() {
        Ok(BTreeMap::new())
    } else {
        load_constructs(module_roots, &source).map_err(|error| error.diagnostic.message)
    };
    let mut lower = Lowerer {
        packet,
        source,
        plan,
        package,
        generated: BTreeMap::new(),
        operations: BTreeMap::new(),
        diagnostics: Vec::new(),
        constructs,
        used_constructs: BTreeMap::new(),
        state_field_spans: BTreeMap::new(),
    };
    let mut types = Vec::new();
    let mut declarations: Vec<_> = packet
        .roots
        .iter()
        .filter_map(|id| packet.nodes.get(*id))
        .collect();
    declarations.sort_by(|left, right| left.name.cmp(&right.name));
    lower.bind_interfaces(&declarations);
    // Declaration-level value sites choose the shared Integer origin before
    // record fields, preserving the frontend's two-pass attribution.
    declarations.sort_by_key(|node| node.kind == "Model" && node.indexer.is_none());
    for node in declarations {
        if let Some(identity) = lower.plan.types.get(&node.id).cloned() {
            if let Some(definition) = lower.definition(node, &identity) {
                types.push(definition);
            }
        }
    }
    if types.is_empty() && lower.diagnostics.is_empty() {
        lower.refuse(
            None,
            UNSUPPORTED,
            "the package supplies no named TypeSpec types",
        );
    }
    if !lower.diagnostics.is_empty() {
        lower.diagnostics.sort_by(|left, right| {
            left.span
                .cmp(&right.span)
                .then(left.code.cmp(right.code))
                .then(left.message.cmp(&right.message))
        });
        return Err(CompileError::Lowering(lower.diagnostics));
    }
    types.extend(lower.generated.into_values());
    sort_identities(&mut types);
    let profile_versions: Vec<_> = profile
        .into_iter()
        .filter_map(|profile| profile.declaration["version"].as_str())
        .collect();
    let mapping_versions: Vec<_> = profile
        .into_iter()
        .flat_map(|profile| &profile.mappings)
        .filter_map(|mapping| mapping["version"].as_str())
        .collect();
    let document = json!({
        "contractVersion": "2.0.0",
        "canonicalization": {"algorithm": "rfc8785-v1"},
        "source": {"identity": lower.source, "version": root.version, "dialect": "typespec"},
        "package": {"identity": root.identity, "version": root.version, "mappingVersions": mapping_versions, "profileVersions": profile_versions},
        "constructs": lower.used_constructs.into_values().collect::<Vec<_>>(),
        "types": types,
        "occurrences": [],
        "extensions": []
    });
    let exports = graph.imported_exports();
    let read = read_ir_with_limits(
        document.to_string().as_bytes(),
        ImportedExports::Selected(&exports),
        limits,
    )
    .map_err(CompileError::Parse)?;
    if read.diagnostics().iter().any(|finding| finding.blocking) {
        let mut diagnostics = read.diagnostics().to_vec();
        for diagnostic in &mut diagnostics {
            if diagnostic.pointer.ends_with("/stateField") {
                if let Some(locus) = lower.state_field_spans.get(&diagnostic.owner) {
                    diagnostic.locus = Some(agent_ix_extraction_frontend::reader_json(locus));
                }
            }
        }
        return Err(CompileError::Admission(diagnostics));
    }
    Ok(read)
}

struct Lowerer<'a> {
    packet: &'a Packet,
    package: PackageIdentity,
    source: String,
    plan: IdentityPlan,
    generated: BTreeMap<String, Value>,
    operations: BTreeMap<String, Vec<&'a Node>>,
    diagnostics: Vec<Finding>,
    constructs: Result<BTreeMap<ConstructKind, Construct>, String>,
    used_constructs: BTreeMap<ConstructKind, Value>,
    state_field_spans: BTreeMap<String, Value>,
}

impl Lowerer<'_> {
    #[implements("FR-053-AC-21")]
    fn definition(&mut self, node: &Node, identity: &str) -> Option<Value> {
        let origin = self.origin(node.span.as_ref()?);
        let name = node.name.as_deref()?;
        let allowed = [
            "@role",
            "@unknownPolicy",
            "@semanticReference",
            "@stateMachine",
            "@transition",
            "@relationship",
            "@clause",
            "@doc",
            "@minValue",
            "@maxValue",
            "@minValueExclusive",
            "@maxValueExclusive",
            "@minLength",
            "@maxLength",
            "@minItems",
            "@maxItems",
            "@pattern",
            "@format",
        ];
        let uses = self.decorators(node, &allowed);
        let state_machine = uses
            .get("@stateMachine")
            .map(|applications| applications[0]);
        if let Some(application) = state_machine {
            if node.kind != "Model"
                || node.base.is_some()
                || node.indexer.is_some()
                || uses.contains_key("@semanticReference")
            {
                self.refuse(
                    application.span.as_ref(),
                    UNSUPPORTED,
                    "@stateMachine requires a non-indexed, non-reference model with no base",
                );
                return None;
            }
        } else if let Some(transitions) = uses.get("@transition") {
            for application in transitions {
                self.refuse(
                    application.span.as_ref(),
                    UNSUPPORTED,
                    "@transition requires @stateMachine on the same model",
                );
            }
        }
        let mut roles = uses
            .get("@role")
            .into_iter()
            .flatten()
            .filter_map(|app| self.string_argument(app, 0))
            .collect::<Vec<_>>();
        roles.sort_unstable();
        roles.dedup();
        let policy = uses
            .get("@unknownPolicy")
            .and_then(|applications| self.string_argument(applications[0], 0))
            .unwrap_or("reject");
        if !matches!(policy, "reject" | "preserve" | "surface") {
            self.refuse(
                uses.get("@unknownPolicy")
                    .and_then(|items| items[0].span.as_ref()),
                INVALID_ARGUMENT,
                "invalid @unknownPolicy",
            );
        }
        let mut result = json!({
            "identity": identity, "displayName": name, "roles": roles, "origin": origin,
            "constraints": [], "extensions": extensions(node), "unknownPolicy": policy
        });
        let clauses = self.clauses(node, &uses);
        if !clauses.is_empty() {
            result["clauses"] = clauses.into();
        }
        match node.kind.as_str() {
            "Model" if uses.contains_key("@semanticReference") => {
                let application = uses["@semanticReference"][0];
                if !node.members.is_empty() || node.indexer.is_some() || node.base.is_some() {
                    self.refuse(
                        application.span.as_ref(),
                        UNSUPPORTED,
                        "@semanticReference requires an empty model",
                    );
                    return None;
                }
                let target = self.string_argument(application, 0)?;
                result["kind"] = "reference".into();
                result["target"] = target.into();
            }
            "Model" if node.indexer.is_some() => {
                let (kind, member, target) = self.indexed_type(node)?;
                result["kind"] = kind.into();
                result[member] = target.into();
            }
            "Model" if node.indexer.is_none() && node.base.is_none() => {
                let mut fields: Vec<_> = node
                    .members
                    .iter()
                    .filter_map(|id| self.packet.nodes.get(*id))
                    .filter_map(|field| self.field(node, field, None))
                    .collect();
                sort_identities(&mut fields);
                result["kind"] = "record".into();
                result["fields"] = fields.into();
                let operations = self.operations_for(node, &result["clauses"]);
                if !operations.is_empty() {
                    result["operations"] = operations.into();
                }
            }
            "Scalar" => {
                let Some(base) = node.base.and_then(|id| self.packet.nodes.get(id)) else {
                    self.refuse(
                        node.span.as_ref(),
                        "agent-ix.compiler.UNSUPPORTED_SCALAR_BASE",
                        "the checked scalar has no admitted base",
                    );
                    return None;
                };
                if let Some(target) = self.plan.types.get(&base.id) {
                    result["kind"] = "alias".into();
                    result["target"] = target.as_str().into();
                } else if let Some((scalar, _)) = standard_scalar(base) {
                    result["kind"] = "scalar".into();
                    result["scalar"] = scalar.into();
                } else {
                    self.refuse(
                        node.span.as_ref(),
                        "agent-ix.compiler.UNSUPPORTED_SCALAR_BASE",
                        "the checked scalar base cannot be lowered",
                    );
                    return None;
                }
            }
            "Enum" | "Union" => {
                let union = node.kind == "Union";
                let mut variants: Vec<_> = node
                    .members
                    .iter()
                    .filter_map(|id| self.packet.nodes.get(*id))
                    .filter_map(|variant| self.variant(node, variant, union))
                    .collect();
                sort_identities(&mut variants);
                result["kind"] = if union { "union" } else { "enum" }.into();
                result["variants"] = variants.into();
            }
            _ => {
                self.refuse(
                    node.span.as_ref(),
                    UNSUPPORTED,
                    format!(
                        "checked {} declaration {name} has no native lowering",
                        node.kind
                    ),
                );
                return None;
            }
        }
        if let Some(application) = state_machine {
            self.lower_state_machine(
                node,
                application,
                uses.get("@transition").map_or(&[], Vec::as_slice),
                &mut result,
            )?;
        }
        if result["kind"] == "record" {
            let relationships = self.relationships(node, identity, &uses);
            if !relationships.is_empty() {
                result["relationships"] = relationships.into();
            }
        } else {
            for application in uses.get("@relationship").into_iter().flatten() {
                self.refuse(
                    application.span.as_ref(),
                    "agent-ix.semantic-ir.NODES_ON_NON_RECORD",
                    "@relationship requires a record",
                );
            }
            if state_machine.is_none() && self.operations.contains_key(name) {
                self.refuse(
                    node.span.as_ref(),
                    "agent-ix.semantic-ir.NODES_ON_NON_RECORD",
                    "operations require a record or a state machine",
                );
            }
        }
        let scalar = self.scalar(node);
        result["constraints"] = self
            .constraints(&uses, name, None, identity, scalar, node.span.as_ref())
            .into();
        Some(result)
    }

    fn indexed_type(&mut self, node: &Node) -> Option<(&'static str, &'static str, String)> {
        let indexer = node.indexer.as_ref()?;
        let key = self.packet.nodes.get(indexer.key)?;
        let target = self.packet.nodes.get(indexer.value)?;
        if !key.standard {
            self.refuse(
                node.span.as_ref(),
                UNSUPPORTED,
                "an indexer requires a TypeSpec built-in key",
            );
            return None;
        }
        let Some((kind, member)) = indexer_kind(key) else {
            self.refuse(
                node.span.as_ref(),
                UNSUPPORTED,
                "the checked indexer key has no native lowering",
            );
            return None;
        };
        Some((
            kind,
            member,
            self.value_site_reference(node, node, member, target)?,
        ))
    }

    fn variant(&mut self, owner: &Node, variant: &Node, union: bool) -> Option<Value> {
        let span = variant.span.as_ref().or(owner.span.as_ref());
        if !union && variant.value.is_some() {
            self.refuse(
                span,
                "agent-ix.compiler.UNSUPPORTED_LOSS",
                "an enum member with an assigned value cannot be lowered",
            );
            return None;
        }
        self.decorators(variant, &[]);
        let Some(name) = variant.name.as_deref() else {
            self.refuse(span, UNSUPPORTED, "an unnamed variant cannot be lowered");
            return None;
        };
        let owner_name = slug(owner.name.as_deref()?).ok()?;
        let identity = match self.package.variant_identity(&owner_name, name) {
            Ok(identity) => identity,
            Err(error) => {
                self.refuse(
                    span,
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    error.to_string(),
                );
                return None;
            }
        };
        let origin = if union { owner.span.as_ref() } else { span }?;
        let mut result = json!({"identity": identity, "name": name, "origin": self.origin(origin)});
        if union {
            let target = variant.type_ref.and_then(|id| self.packet.nodes.get(id))?;
            result["payloadType"] = self
                .value_site_reference(owner, variant, name, target)?
                .into();
        }
        Some(result)
    }

    #[implements("FR-053-AC-18")]
    fn value_site_reference(
        &mut self,
        owner: &Node,
        site: &Node,
        name: &str,
        target: &Node,
    ) -> Option<String> {
        let span = site.span.as_ref().or(owner.span.as_ref());
        self.direct_width_reference(owner, site, name, target, (owner.span.as_ref(), span))
    }

    #[implements("FR-053-AC-20")]
    fn direct_width_reference(
        &mut self,
        owner: &Node,
        site: &Node,
        name: &str,
        target: &Node,
        (origin, locus): (Option<&Span>, Option<&Span>),
    ) -> Option<String> {
        let Some(bounds) = integer_width(target) else {
            return self.reference(target, locus);
        };
        let alias = self.plan.width_aliases.get(&(owner.id, site.id))?.clone();
        let (_, display_name) = alias.rsplit_once('/')?;
        self.width_alias(
            (owner.name.as_deref()?, name),
            origin?,
            &alias,
            bounds,
            &Applications::new(),
            Some(display_name),
        )?;
        Some(alias)
    }

    fn reference(&mut self, target: &Node, span: Option<&Span>) -> Option<String> {
        if let Some(identity) = self.plan.types.get(&target.id) {
            return Some(identity.clone());
        }
        if let Some((scalar, kernel)) = standard_scalar(target) {
            if scalar == "date" {
                self.refuse(
                    span,
                    "agent-ix.compiler.UNSUPPORTED_SCALAR_BASE",
                    "date has no native kernel scalar",
                );
                return None;
            }
            return Some(format!("ix://filament/native/{kernel}"));
        }
        if target.kind == "Intrinsic" && target.name.as_deref() == Some("unknown") {
            return Some("ix://filament/native/JsonObject".to_owned());
        }
        self.refuse(
            span,
            "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
            "the checked type has no native or selected declaration",
        );
        None
    }

    fn field(&mut self, owner: &Node, field: &Node, operation: Option<&str>) -> Option<Value> {
        let Some(span) = field.span.as_ref() else {
            self.refuse(
                owner.span.as_ref(),
                "agent-ix.compiler.SOURCE_OUTSIDE_PACKAGE",
                "the checked field has no source identity claim",
            );
            return None;
        };
        let name = field.name.as_deref()?;
        let owner_name = owner.name.as_deref()?;
        let identity = if let Some(operation) = operation {
            let owner_slug = slug(owner_name).ok()?;
            match self.package.param_identity(&owner_slug, operation, name) {
                Ok(identity) => identity,
                Err(error) => {
                    self.refuse(
                        Some(span),
                        "agent-ix.compiler.UNSLUGGABLE_NAME",
                        error.to_string(),
                    );
                    return None;
                }
            }
        } else {
            self.plan.fields.get(&(owner.id, field.id))?.clone()
        };
        let allowed = [
            "@doc",
            "@identityField",
            "@unit",
            "@presence",
            "@multiplicity",
            "@collection",
            "@defaultKind",
            "@decimal",
            "@minValue",
            "@maxValue",
            "@minValueExclusive",
            "@maxValueExclusive",
            "@minLength",
            "@maxLength",
            "@minItems",
            "@maxItems",
            "@format",
            "@pattern",
        ];
        let uses = self.decorators(field, &allowed);
        let Some((target, nullable, collection)) = member_shape(self.packet, field) else {
            self.refuse(
                Some(span),
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                format!("the checked type of {name} cannot be resolved"),
            );
            return None;
        };
        let constraints = self.constraints(
            &uses,
            owner_name,
            Some((name, operation)),
            &identity,
            self.scalar(target),
            Some(span),
        );
        let type_ref =
            if let Some(alias) = self.plan.width_aliases.get(&(owner.id, field.id)).cloned() {
                let bounds = integer_width(target)?;
                if let Some(operation) = operation {
                    self.parameter_width_alias(
                        (owner_name, operation, name),
                        span,
                        &alias,
                        bounds,
                        &constraints,
                    )?;
                } else {
                    self.width_alias((owner_name, name), span, &alias, bounds, &uses, None)?;
                }
                alias
            } else {
                self.reference(target, Some(span))?
            };
        let optional = field.optional.unwrap_or(false);
        let explicit_presence = uses
            .get("@presence")
            .and_then(|items| self.string_argument(items[0], 0));
        let presence = explicit_presence.unwrap_or(if optional { "optional" } else { "required" });
        if !matches!(presence, "required" | "optional") {
            self.refuse(
                uses.get("@presence")
                    .and_then(|items| items[0].span.as_ref()),
                INVALID_ARGUMENT,
                "invalid @presence",
            );
        }
        let mut lower = i64::from(!optional);
        let mut upper = (!collection).then_some(1);
        if let Some(application) = uses.get("@multiplicity").map(|items| items[0]) {
            lower = self
                .number_argument(application, 0)
                .and_then(|text| text.parse().ok())
                .unwrap_or(-1);
            upper = application
                .arguments
                .get(1)
                .and_then(|_| self.number_argument(application, 1))
                .and_then(|text| text.parse().ok());
            if lower < 0 || upper.is_some_and(|upper| upper < lower) {
                self.refuse(
                    application.span.as_ref(),
                    "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                    "invalid @multiplicity bounds",
                );
            }
        }
        let mut multiplicity = json!({"lower": lower, "ordered": false, "unique": false});
        if let Some(upper) = upper {
            multiplicity["upper"] = upper.into();
        }
        if upper.is_none_or(|upper| upper > 1) {
            if let Some(application) = uses.get("@collection").map(|items| items[0]) {
                for (index, key) in ["ordered", "unique"].into_iter().enumerate() {
                    match application.arguments.get(index).map(|arg| &arg.value) {
                        Some(CheckedValue::BooleanValue { value }) => {
                            multiplicity[key] = (*value).into()
                        }
                        _ => self.refuse(
                            application.span.as_ref(),
                            INVALID_ARGUMENT,
                            "@collection requires two booleans",
                        ),
                    }
                }
            }
        }
        let mut extensions = extensions(field);
        if uses.contains_key("@identityField") {
            extensions.push(extension("identity", false, json!({"identity": true})));
        }
        let decimal = uses.get("@decimal").and_then(|items| {
            let application = items[0];
            let precision = self
                .number_argument(application, 0)
                .and_then(|text| text.parse::<u8>().ok());
            let scale = self
                .number_argument(application, 1)
                .and_then(|text| text.parse::<u8>().ok());
            match (precision, scale) {
                (Some(precision), Some(scale))
                    if (1..=38).contains(&precision)
                        && scale <= precision
                        && self.scalar(target) == Some("decimal") =>
                {
                    Some(json!({"precision": precision, "scale": scale}))
                }
                _ => {
                    self.refuse(
                        application.span.as_ref(),
                        INVALID_ARGUMENT,
                        "@decimal needs a decimal field with a valid precision and scale",
                    );
                    None
                }
            }
        });
        if let Some(policy) = &decimal {
            extensions.push(extension("decimal", true, policy.clone()));
        }
        sort_identities(&mut extensions);
        let default_kind = uses
            .get("@defaultKind")
            .and_then(|items| self.string_argument(items[0], 0));
        let mut result = json!({
            "identity": identity, "name": name, "typeRef": type_ref, "presence": presence,
            "nullable": nullable || (!collection && target.kind == "Intrinsic" && target.name.as_deref() == Some("unknown")),
            "defaultKind": default_kind.unwrap_or(if field.default.is_some() { "semantic" } else { "none" }),
            "multiplicity": multiplicity, "origin": self.origin(span), "extensions": extensions
        });
        if let Some(policy) = decimal {
            result["decimal"] = policy;
        }
        if let Some(default) = &field.default {
            if let Some(value) = lower_value(self.packet, default, self.scalar(target)) {
                result["defaultValue"] = value;
            } else {
                self.refuse(
                    Some(span),
                    UNSUPPORTED,
                    "the checked default value has no native lowering",
                );
            }
        } else if let Some(application) = uses.get("@defaultKind").map(|items| items[0]) {
            self.refuse(
                application.span.as_ref(),
                "agent-ix.compiler.DEFAULT_KIND_WITHOUT_VALUE",
                "@defaultKind requires an authored default",
            );
        }
        if let Some(application) = uses.get("@unit").map(|items| items[0]) {
            if let Some(unit) = self.string_argument(application, 0) {
                result["unit"] = unit.into();
            }
        }
        if !constraints.is_empty() {
            result["constraints"] = constraints.into();
        }
        Some(result)
    }

    fn width_alias(
        &mut self,
        (owner_name, field): (&str, &str),
        span: &Span,
        identity: &str,
        bounds: (i128, i128),
        uses: &Applications<'_>,
        display_name: Option<&str>,
    ) -> Option<()> {
        let integer = self.integer_width_target(span)?;
        let origin = self.origin(span);
        let mut constraints = Vec::new();
        for (name, keyword, value) in [
            ("@minValue", "min", bounds.0),
            ("@maxValue", "max", bounds.1),
        ] {
            if uses.contains_key(name) {
                continue;
            }
            let owner_id = slug(owner_name).ok()?;
            let constraint_identity = self
                .package
                .constraint_identity(&owner_id, field, keyword)
                .ok()?;
            constraints.push(json!({
                "identity": constraint_identity, "keyword": keyword, "operands": {"value": value.to_string()},
                "appliesTo": identity, "diagnosticCode": diagnostic_code(&self.package, owner_name, field, keyword), "origin": origin
            }));
        }
        let name = if let Some(display_name) = display_name {
            display_name.to_owned()
        } else {
            // Existing field aliases use identity order. Declaration-level
            // value sites emit the lower bound before the upper bound.
            sort_identities(&mut constraints);
            let mut chars = field.chars();
            format!(
                "{owner_name}{}{}",
                chars.next()?.to_ascii_uppercase(),
                chars.as_str()
            )
        };
        self.emit_width_alias(identity, name, integer, constraints, origin);
        Some(())
    }

    fn integer_width_target(&mut self, span: &Span) -> Option<String> {
        let integer = self.package.type_identity("Integer").ok()?;
        if let Some((authored, _)) = self
            .plan
            .types
            .iter()
            .find(|(_, identity)| **identity == integer)
        {
            if self
                .packet
                .nodes
                .get(*authored)
                .and_then(|node| self.scalar(node))
                != Some("integer")
            {
                self.refuse(
                    Some(span),
                    "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
                    "the width alias needs the package's unbounded Integer scalar",
                );
                return None;
            }
        } else {
            let origin = self.origin(span);
            self.generated.entry(integer.clone()).or_insert_with(|| json!({
                "identity": integer, "displayName": "Integer", "kind": "scalar", "scalar": "integer",
                "constraints": [], "extensions": [], "roles": [], "unknownPolicy": "reject", "origin": origin
            }));
        }
        Some(integer)
    }

    fn emit_width_alias(
        &mut self,
        identity: &str,
        name: String,
        integer: String,
        constraints: Vec<Value>,
        origin: Value,
    ) {
        self.generated.insert(identity.to_owned(), json!({
            "identity": identity, "displayName": name, "kind": "alias", "target": integer,
            "constraints": constraints, "extensions": [], "roles": [], "unknownPolicy": "reject", "origin": origin
        }));
    }

    #[implements("FR-053-AC-19")]
    fn parameter_width_alias(
        &mut self,
        (owner, operation, parameter): (&str, &str, &str),
        span: &Span,
        alias: &str,
        (min, max): (i128, i128),
        authored: &[Value],
    ) -> Option<()> {
        let integer = self.integer_width_target(span)?;
        let origin = self.origin(span);
        let package_prefix = format!("ix://{}/", self.package.package());
        let parameter_path = alias
            .strip_prefix(&package_prefix)?
            .strip_suffix("/width")?;
        let identity = format!("{package_prefix}constraint/{parameter_path}");
        let prefix = format!(
            "agent-ix.{}.{}_{}__{}",
            slug(self.package.name()).ok()?.to_ascii_lowercase(),
            screaming(owner),
            screaming(operation),
            screaming(parameter),
        );
        let code = |keyword: &str| format!("{prefix}_{}", screaming(keyword));
        let mut constraints = Vec::new();
        for (keyword, value) in [("min", min), ("max", max)] {
            if !authored
                .iter()
                .any(|constraint| constraint["keyword"] == keyword)
            {
                constraints.push(json!({
                    "identity": format!("{identity}/{keyword}"), "keyword": keyword,
                    "operands": {"value": value.to_string()}, "appliesTo": alias,
                    "diagnosticCode": code(keyword), "origin": origin
                }));
            }
        }
        for constraint in authored {
            let keyword = constraint["keyword"].as_str()?;
            constraints.push(json!({
                "identity": format!("{identity}/narrowed/{keyword}"), "keyword": keyword,
                "operands": constraint["operands"], "appliesTo": alias,
                "diagnosticCode": code(keyword), "origin": origin
            }));
        }
        sort_identities(&mut constraints);
        let display_name = alias_display_name(
            &alias_display_name(&alias_display_name("", owner), operation),
            parameter,
        );
        self.emit_width_alias(
            alias,
            format!("{display_name}Param"),
            integer,
            constraints,
            origin,
        );
        Some(())
    }

    fn scalar(&self, node: &Node) -> Option<&'static str> {
        let mut current = node;
        for _ in 0..self.packet.nodes.len() {
            if let Some((scalar, _)) = standard_scalar(current) {
                return Some(scalar);
            }
            if current.kind != "Scalar" {
                return None;
            }
            current = self.packet.nodes.get(current.base?)?;
        }
        None
    }

    fn constraints(
        &mut self,
        uses: &Applications<'_>,
        owner: &str,
        field: Option<(&str, Option<&str>)>,
        target: &str,
        scalar: Option<&str>,
        span: Option<&Span>,
    ) -> Vec<Value> {
        let Some(span) = span else {
            return Vec::new();
        };
        let operation_owner = field
            .and_then(|(_, operation)| operation)
            .and_then(|_| slug(owner).ok());
        let constraint_owner = operation_owner.as_deref().unwrap_or(owner);
        let field = field.map(|(name, operation)| {
            operation.map_or_else(
                || name.to_owned(),
                |operation| format!("{operation}-{name}"),
            )
        });
        let mut constraints = Vec::new();
        for (decorator, keyword) in [
            ("@minValue", "min"),
            ("@maxValue", "max"),
            ("@minValueExclusive", "exclusiveMin"),
            ("@maxValueExclusive", "exclusiveMax"),
            ("@minLength", "minLength"),
            ("@maxLength", "maxLength"),
            ("@minItems", "minItems"),
            ("@maxItems", "maxItems"),
            ("@format", "format"),
            ("@pattern", "pattern"),
        ] {
            let Some(app) = uses.get(decorator).map(|items| items[0]) else {
                continue;
            };
            let numeric_bound = matches!(keyword, "min" | "max" | "exclusiveMin" | "exclusiveMax");
            let operand = if matches!(keyword, "format" | "pattern") {
                self.string_argument(app, 0).map(Value::from)
            } else {
                self.number_argument(app, 0).and_then(|text| {
                    if numeric_bound && matches!(scalar, Some("integer" | "decimal")) {
                        Some(Value::from(text))
                    } else {
                        text.parse::<serde_json::Number>().ok().map(Value::Number)
                    }
                })
            };
            let Some(operand) = operand else {
                self.refuse(
                    app.span.as_ref(),
                    INVALID_ARGUMENT,
                    format!("invalid {decorator} operand"),
                );
                continue;
            };
            let identity = if let Some(field) = field.as_deref() {
                self.package
                    .constraint_identity(constraint_owner, field, keyword)
                    .ok()
            } else {
                slug(owner).ok().map(|owner| {
                    format!(
                        "ix://{}/constraint/{owner}-{keyword}",
                        self.package.package()
                    )
                })
            };
            let Some(identity) = identity else {
                self.refuse(
                    app.span.as_ref(),
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    "cannot mint constraint identity",
                );
                continue;
            };
            let operand_key = match keyword {
                "format" => "name",
                "pattern" => "regex",
                _ => "value",
            };
            let diagnostic = diagnostic_code(
                &self.package,
                owner,
                field.as_deref().unwrap_or_default(),
                keyword,
            );
            let mut operands = json!({(operand_key): operand});
            if keyword == "pattern" {
                operands["dialect"] = "ecma-262".into();
            }
            constraints.push(json!({
                "identity": identity, "keyword": keyword, "operands": operands,
                "appliesTo": target, "diagnosticCode": diagnostic, "origin": self.origin(span)
            }));
        }
        sort_identities(&mut constraints);
        constraints
    }

    fn decorators<'a>(&mut self, node: &'a Node, allowed: &[&str]) -> Applications<'a> {
        let mut uses = BTreeMap::<&str, Vec<&Decorator>>::new();
        for application in &node.decorators {
            let Some(span) = &application.span else {
                continue;
            };
            let name = application.name.as_deref().unwrap_or("unknown decorator");
            if !allowed.contains(&name)
                || !matches!(
                    application.namespace.as_deref(),
                    Some(DECORATORS | "TypeSpec")
                )
            {
                self.refuse(
                    Some(span),
                    UNSUPPORTED,
                    format!("the native lowering does not handle {name} here"),
                );
                continue;
            }
            uses.entry(name).or_default().push(application);
        }
        for (name, applications) in &mut uses {
            applications.sort_by(|left, right| left.span.cmp(&right.span));
            if !matches!(
                *name,
                "@role"
                    | "@relationship"
                    | "@clause"
                    | "@pre"
                    | "@post"
                    | "@semanticExtension"
                    | "@transition"
            ) {
                for repeated in applications.iter().skip(1) {
                    self.diagnostics.push(Finding {
                        code: "agent-ix.compiler.DUPLICATE_DECORATOR",
                        span: repeated.span.clone(),
                        related: applications[0].span.clone().into_iter().collect(),
                        message: format!("{name} is applied more than once"),
                    });
                }
            }
        }
        uses
    }

    fn string_argument<'a>(
        &mut self,
        application: &'a Decorator,
        position: usize,
    ) -> Option<&'a str> {
        match application
            .arguments
            .get(position)
            .map(|argument| &argument.value)
        {
            Some(CheckedValue::StringValue { value }) => Some(value),
            _ => {
                self.refuse(
                    application.span.as_ref(),
                    INVALID_ARGUMENT,
                    "the decorator requires a string argument",
                );
                None
            }
        }
    }

    fn number_argument<'a>(
        &mut self,
        application: &'a Decorator,
        position: usize,
    ) -> Option<&'a str> {
        match application
            .arguments
            .get(position)
            .map(|argument| &argument.value)
        {
            Some(CheckedValue::NumericValue { text }) => Some(text),
            _ => {
                self.refuse(
                    application.span.as_ref(),
                    INVALID_ARGUMENT,
                    "the decorator requires a numeric argument",
                );
                None
            }
        }
    }

    fn refuse(&mut self, span: Option<&Span>, code: &'static str, message: impl Into<String>) {
        self.diagnostics.push(Finding {
            span: span.cloned(),
            code,
            related: Vec::new(),
            message: message.into(),
        });
    }

    fn origin(&self, span: &Span) -> Value {
        json!({"source": {"sourceIdentity": self.source, "path": span.path, "startLine": span.start_line, "startColumn": span.start_column}})
    }
}

type Applications<'a> = BTreeMap<&'a str, Vec<&'a Decorator>>;

fn standard_scalar(node: &Node) -> Option<(&'static str, &'static str)> {
    if node.kind != "Scalar" || !node.standard {
        return None;
    }
    match node.name.as_deref()? {
        "boolean" => Some(("boolean", "Boolean")),
        "int8" | "int16" | "int32" | "int64" | "integer" | "safeint" | "uint8" | "uint16"
        | "uint32" | "uint64" => Some(("integer", "Integer")),
        "float" | "float64" => Some(("float64", "Float64")),
        "float32" => Some(("float32", "Float32")),
        "decimal" | "decimal128" => Some(("decimal", "Decimal")),
        "string" | "url" => Some(("string", "String")),
        "bytes" => Some(("bytes", "Bytes")),
        "plainDate" => Some(("date", "Date")),
        "utcDateTime" | "offsetDateTime" | "plainTime" => Some(("datetime", "Timestamp")),
        "duration" => Some(("duration", "Duration")),
        _ => None,
    }
}

fn lower_value(packet: &Packet, value: &CheckedValue, scalar: Option<&str>) -> Option<Value> {
    match value {
        CheckedValue::StringValue { value } => Some(Value::from(value.as_str())),
        CheckedValue::BooleanValue { value } => Some(Value::from(*value)),
        CheckedValue::NullValue { .. } => Some(Value::Null),
        CheckedValue::NumericValue { text } if matches!(scalar, Some("integer" | "decimal")) => {
            Some(Value::from(text.as_str()))
        }
        CheckedValue::NumericValue { text } => text.parse().ok().map(Value::Number),
        CheckedValue::EnumValue { type_ref } => packet
            .nodes
            .get(*type_ref)?
            .name
            .as_deref()
            .map(Value::from),
        CheckedValue::ArrayValue { items } => items
            .iter()
            .map(|item| lower_value(packet, item, scalar))
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        CheckedValue::ObjectValue { fields } => fields
            .iter()
            .map(|(key, value)| Some((key.clone(), lower_value(packet, value, None)?)))
            .collect::<Option<serde_json::Map<_, _>>>()
            .map(Value::Object),
        _ => None,
    }
}

fn extensions(node: &Node) -> Vec<Value> {
    node.documentation
        .as_deref()
        .map(|text| extension("doc", false, json!({"text": text})))
        .into_iter()
        .collect()
}

fn extension(name: &str, required: bool, payload: Value) -> Value {
    json!({"identity": format!("ix://agent-ix/semantic-core/ext/{name}"), "version":"1.0.0", "required": required, "payload": payload})
}

fn sort_identities(values: &mut [Value]) {
    values.sort_by(|left, right| left["identity"].as_str().cmp(&right["identity"].as_str()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_ix_semantic_ir::json::{parse, to_canonical_string};
    use ix_trace_rs::trace;

    #[trace("FR-069-AC-21")]
    #[test]
    fn a_negative_zero_float_default_canonicalizes_as_zero() {
        let packet: Packet =
            serde_json::from_str(r#"{"version":1,"diagnostics":[],"roots":[],"nodes":[]}"#)
                .unwrap();
        let text = CheckedValue::NumericValue { text: "-0".into() };
        let value = lower_value(&packet, &text, Some("float64")).unwrap();
        let document = json!({ "defaultValue": value }).to_string();
        assert_eq!(
            to_canonical_string(&parse(&document).unwrap()),
            r#"{"defaultValue":0}"#
        );
    }
}
