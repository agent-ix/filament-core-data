use super::{
    inhabits_package, integer_width, member_shape, sort_identities, Applications, CheckedValue,
    Decorator, Lowerer, Node, Span, INVALID_ARGUMENT, UNSUPPORTED,
};
use agent_ix_extraction_frontend::slug;
use agent_ix_semantic_ir::diag::is_semantic_identity;
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const PART_OF: &str = agent_ix_extraction_frontend::PART_OF;

impl<'a> Lowerer<'a> {
    pub(super) fn bind_interfaces(&mut self, declarations: &[&'a Node]) {
        let record_names: BTreeSet<_> = declarations
            .iter()
            .copied()
            .filter(|node| inhabits_package(node) && node.kind == "Model" && node.indexer.is_none())
            .filter_map(|node| node.name.as_deref())
            .collect();
        for interface in declarations
            .iter()
            .copied()
            .filter(|node| inhabits_package(node) && node.kind == "Interface")
        {
            let uses = self.decorators(interface, &["@operations", "@doc"]);
            let Some(application) = uses.get("@operations").map(|items| items[0]) else {
                self.refuse(
                    interface.span.as_ref(),
                    UNSUPPORTED,
                    "a TypeSpec interface needs an @operations owner",
                );
                continue;
            };
            let Some(owner) = self.string_argument(application, 0) else {
                continue;
            };
            if !record_names.contains(owner) {
                self.refuse(
                    application.span.as_ref(),
                    UNSUPPORTED,
                    format!("the operations owner {owner} names no checked model"),
                );
                continue;
            }
            self.operations
                .entry(owner.to_owned())
                .or_default()
                .push(interface);
        }
    }

    #[implements("FR-053-AC-11", "FR-053-AC-12")]
    pub(super) fn clauses(&mut self, owner: &Node, uses: &Applications<'_>) -> Vec<Value> {
        let Some(owner_name) = owner.name.as_deref().and_then(|name| slug(name).ok()) else {
            return Vec::new();
        };
        let mut clauses = Vec::new();
        let mut seen = BTreeSet::new();
        for application in uses.get("@clause").into_iter().flatten() {
            let Some(span) = application.span.as_ref() else {
                continue;
            };
            let (Some(language), Some(id), Some(text)) = (
                self.string_argument(application, 0),
                self.string_argument(application, 1),
                self.string_argument(application, 2),
            ) else {
                continue;
            };
            if !seen.insert(id) {
                self.refuse(
                    Some(span),
                    "agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID",
                    format!("clause {id} is declared twice"),
                );
                continue;
            }
            let Ok(slugged) = slug(id) else {
                self.refuse(
                    Some(span),
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    format!("clause {id} has an empty identity segment"),
                );
                continue;
            };
            let mut coordinates = self.origin(span)["source"].clone();
            coordinates["endLine"] = span.end_line.into();
            coordinates["endColumn"] = span.end_column.into();
            clauses.push(json!({
                "identity": format!("ix://{}/clause/{owner_name}-{slugged}", self.package.package()),
                "language": language, "clauseId": id, "text": text, "sourceSpan": coordinates, "origin": self.origin(span)
            }));
        }
        sort_identities(&mut clauses);
        clauses
    }

    #[implements("FR-053-AC-12", "FR-094-AC-16", "FR-094-AC-20")]
    pub(super) fn relationships(
        &mut self,
        owner: &Node,
        identity: &str,
        uses: &Applications<'_>,
    ) -> Vec<Value> {
        let Some(owner_name) = owner.name.as_deref().and_then(|name| slug(name).ok()) else {
            return Vec::new();
        };
        let mut relationships = Vec::new();
        for application in uses.get("@relationship").into_iter().flatten() {
            let Some(span) = application.span.as_ref() else {
                continue;
            };
            let (Some(verb), Some(category), Some(target)) = (
                self.string_argument(application, 0),
                self.string_argument(application, 1),
                self.string_argument(application, 2),
            ) else {
                continue;
            };
            let Some((declared_category, inverse, composite)) = edge_type(verb) else {
                self.refuse(
                    Some(span),
                    "agent-ix.compiler.UNKNOWN_EDGE_VERB",
                    format!("the declared edge vocabulary contains no verb {verb}"),
                );
                continue;
            };
            if declared_category != category {
                self.refuse(Some(span), "agent-ix.compiler.EDGE_CATEGORY_MISMATCH", format!("edge {verb} declares {category}, while the vocabulary declares {declared_category}"));
                continue;
            }
            if !is_semantic_identity(target) {
                self.refuse(
                    Some(span),
                    INVALID_ARGUMENT,
                    "@relationship target must be a semantic identity",
                );
                continue;
            }
            let lower = application
                .arguments
                .get(3)
                .and_then(|_| self.number_argument(application, 3))
                .and_then(|text| text.parse::<i64>().ok());
            let upper = application
                .arguments
                .get(4)
                .and_then(|_| self.number_argument(application, 4))
                .and_then(|text| text.parse::<i64>().ok());
            let upper = upper.or_else(|| lower.is_none().then_some(1));
            let lower = lower.unwrap_or(0);
            if lower < 0 || upper.is_some_and(|upper| upper < lower) {
                self.refuse(
                    Some(span),
                    "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                    "invalid @relationship target bounds",
                );
                continue;
            }
            let mut source_bound = |at| {
                application
                    .arguments
                    .get(at)
                    .and_then(|_| self.number_argument(application, at))
                    .and_then(|text| text.parse::<i64>().ok())
            };
            let source_lower = source_bound(5).unwrap_or(0);
            let source_upper = source_bound(6);
            if source_lower < 0 || source_upper.is_some_and(|upper| upper < source_lower) {
                let at = if source_lower < 0 { 5 } else { 6 };
                let location = application
                    .arguments
                    .get(at)
                    .and_then(|argument| argument.span.as_ref())
                    .unwrap_or(span);
                self.refuse(
                    Some(location),
                    "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                    "invalid @relationship source bounds",
                );
                continue;
            }
            let Some(target_name) = target.rsplit('/').next().and_then(|name| slug(name).ok())
            else {
                self.refuse(
                    Some(span),
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    "the relationship target has an empty identity segment",
                );
                continue;
            };
            let relationship =
                match self
                    .package
                    .relationship_identity(&owner_name, verb, &target_name)
                {
                    Ok(identity) => identity,
                    Err(error) => {
                        self.refuse(
                            Some(span),
                            "agent-ix.compiler.UNSLUGGABLE_NAME",
                            error.to_string(),
                        );
                        continue;
                    }
                };
            let mut target_end =
                json!({"type": target, "multiplicity": multiplicity(lower, upper)});
            if let Some(inverse) = inverse {
                target_end["role"] = inverse.into();
            }
            relationships.push(json!({
                "identity": relationship, "category": category, "composite": composite,
                "direction": "source-to-target",
                "sourceEnd": {"type": identity, "role": verb, "multiplicity": multiplicity(source_lower, source_upper)},
                "targetEnd": target_end, "origin": self.origin(span)
            }));
        }
        sort_identities(&mut relationships);
        relationships
    }

    #[implements("FR-053-AC-11", "FR-053-AC-12")]
    pub(super) fn operations_for(&mut self, owner: &Node, clauses: &Value) -> Vec<Value> {
        let Some(name) = owner.name.as_deref() else {
            return Vec::new();
        };
        let Some(interfaces) = self.operations.get(name).cloned() else {
            return Vec::new();
        };
        let clause_ids: BTreeSet<_> = clauses
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|clause| clause["clauseId"].as_str())
            .collect();
        let mut operations = Vec::new();
        for operation in interfaces
            .into_iter()
            .flat_map(|interface| &interface.members)
            .filter_map(|id| self.packet.nodes.get(*id))
        {
            if let Some(value) = self.operation(owner, operation, &clause_ids) {
                operations.push(value);
            }
        }
        sort_identities(&mut operations);
        operations
    }

    fn operation(
        &mut self,
        owner: &Node,
        operation: &Node,
        clause_ids: &BTreeSet<&str>,
    ) -> Option<Value> {
        let span = operation.span.as_ref().or(owner.span.as_ref())?;
        let name = operation.name.as_deref()?;
        let owner_slug = slug(owner.name.as_deref()?).ok()?;
        let identity = match self.package.operation_identity(&owner_slug, name) {
            Ok(identity) => identity,
            Err(error) => {
                self.refuse(
                    Some(span),
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    error.to_string(),
                );
                return None;
            }
        };
        let uses = self.decorators(operation, &["@pre", "@post", "@doc", "@fails"]);
        let pre = self.operation_conditions(&uses, "@pre", clause_ids, span);
        let post = self.operation_conditions(&uses, "@post", clause_ids, span);
        let mut params: Vec<_> = operation
            .members
            .iter()
            .filter_map(|id| self.packet.nodes.get(*id))
            .filter_map(|parameter| self.field(owner, parameter, Some(name)))
            .collect();
        sort_identities(&mut params);
        let mut occurrence = json!({"identity": identity, "name": name, "params": params, "pre": pre, "post": post, "origin": self.origin(span)});
        if let Some((target, nullable, collection)) = member_shape(self.packet, operation) {
            if target.kind != "Intrinsic" || target.name.as_deref() != Some("void") {
                let identity = self.direct_width_reference(
                    owner,
                    operation,
                    &format!("{name}-Return"),
                    target,
                    (Some(span), Some(span)),
                )?;
                occurrence["returns"] = json!({"typeRef": identity, "multiplicity": multiplicity(1, (!collection).then_some(1)), "nullable": nullable && integer_width(target).is_none()});
            }
        } else {
            self.refuse(
                Some(span),
                UNSUPPORTED,
                "the checked operation return type has no native lowering",
            );
            return None;
        }
        if let Some(application) = uses
            .get("@fails")
            .and_then(|applications| applications.first())
        {
            let failure = self.failure_type(owner, application)?;
            occurrence["fails"] = json!({"typeRef": failure});
        }
        Some(occurrence)
    }

    /// The identity of the type an `@fails` application names. The checker hands
    /// a declaration over as a type argument; an interface or a namespace has no
    /// instances, so no value of it can be the failure.
    #[implements("FR-157-AC-5")]
    #[implements("FR-157-AC-7")]
    #[implements("FR-157-AC-8")]
    fn failure_type(&mut self, owner: &Node, application: &Decorator) -> Option<String> {
        let Some(CheckedValue::Type { type_ref }) = application
            .arguments
            .first()
            .map(|argument| &argument.value)
        else {
            self.refuse(
                application.span.as_ref(),
                INVALID_ARGUMENT,
                "@fails requires a type argument",
            );
            return None;
        };
        let target = self.packet.nodes.get(*type_ref)?;
        if matches!(
            target.kind.as_str(),
            "String" | "Number" | "Boolean" | "Tuple" | "StringTemplate"
        ) {
            self.refuse(
                application.span.as_ref(),
                INVALID_ARGUMENT,
                "@fails requires a type, not a literal",
            );
            return None;
        }
        if matches!(target.kind.as_str(), "Interface" | "Namespace") {
            self.refuse(
                application.span.as_ref(),
                UNSUPPORTED,
                "@fails names a type with instances, and an interface or a namespace has none",
            );
            return None;
        }
        self.reference(target, application.span.as_ref().or(owner.span.as_ref()))
    }

    fn operation_conditions<'b>(
        &mut self,
        uses: &Applications<'b>,
        key: &str,
        ids: &BTreeSet<&str>,
        span: &Span,
    ) -> BTreeSet<&'b str> {
        let mut conditions = BTreeSet::new();
        for application in uses.get(key).into_iter().flatten() {
            let Some(id) = self.string_argument(application, 0) else {
                continue;
            };
            if !ids.contains(id) {
                self.refuse(
                    Some(span),
                    "agent-ix.semantic-ir.DANGLING_CLAUSE_REF",
                    format!("{key} names an undeclared clause {id}"),
                );
            }
            conditions.insert(id);
        }
        conditions
    }
}

fn multiplicity(lower: i64, upper: Option<i64>) -> Value {
    let mut value = json!({"lower": lower, "ordered": false, "unique": false});
    if let Some(upper) = upper {
        value["upper"] = upper.into();
    }
    value
}

fn edge_type(verb: &str) -> Option<(&'static str, Option<&'static str>, bool)> {
    Some(match verb {
        "contains" | "aggregates" => ("structural", Some(PART_OF), true),
        "composes" => ("structural", Some("composed_by"), false),
        "contained_by" => ("structural", Some("contains"), false),
        "calls" => ("behavioral", Some("called_by"), false),
        "triggers" => ("behavioral", None, false),
        "reads" | "writes" => ("dataflow", None, false),
        "publishes" => ("dataflow", Some("consumed_by"), false),
        "depends_on" | "persists" => ("dependency", None, false),
        "implements" => ("dependency", Some("implemented_by"), false),
        "operates_on" => ("realization", None, false),
        "references" | "traces_to" | "verifies" => ("traceability", None, false),
        "derives_from" => ("traceability", Some("derives_into"), false),
        _ => return None,
    })
}
