"""Independent Python reader for semantic IR contract 2.0.0 (issue #93, TC-232).

This is test-only evidence: it is the second reader that FR-020-AC-8 requires,
implemented without reference to the TypeScript reader's code so that the two
can disagree. It validates a document against the published JSON Schema family
with ``jsonschema`` and then applies the cross-field rules of FR-027..FR-030.

Run as a script to print one JSON verdict per golden fixture, schema negative
case, and reader negative case::

    python tests/semantic_ir_reader.py --verdicts

The TypeScript suite compares that output with its own verdicts.
"""

from __future__ import annotations

import copy
import json
import math
import re
import struct
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_ROOT = ROOT / "schema" / "semantic" / "v1"
FIXTURE_ROOT = ROOT / "fixtures" / "semantic" / "v1"

CATEGORIES = {
    "structural",
    "behavioral",
    "dataflow",
    "dependency",
    "realization",
    "governance",
    "traceability",
}
CORE_LANGUAGES = {"filament", "ocl", "sysml", "fretish"}
NAMESPACED = re.compile(r"^[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*$")
BOUNDS = {"min", "max", "exclusiveMin", "exclusiveMax"}
TEMPORAL = {"date", "datetime", "duration"}

# A native value type reference (gap 1 of FCD #199/#200): `ix://filament/native/<Name>`
# declares no node, over the closed set of kernel scalars below.
NATIVE_PREFIX = "ix://filament/native/"
NATIVE_SCALARS = {
    "UUID": "uuid",
    "Boolean": "boolean",
    "Integer": "integer",
    "Decimal": "decimal",
    "Float32": "float32",
    "Float64": "float64",
    "String": "string",
    "Timestamp": "datetime",
    "Duration": "duration",
    "Bytes": "bytes",
    "JsonObject": "any",
    # FR-146 "The native set": not a kernel scalar; wire form is the canonical
    # rational string.
    "Rational": "string",
}


def _native_scalar(identity: Any) -> str | None:
    if not isinstance(identity, str) or not identity.startswith(NATIVE_PREFIX):
        return None
    return NATIVE_SCALARS.get(identity[len(NATIVE_PREFIX) :])


APPLICABILITY: dict[str, set[str]] = {
    "min": {"integer", "decimal", "float32", "float64", *TEMPORAL},
    "max": {"integer", "decimal", "float32", "float64", *TEMPORAL},
    "exclusiveMin": {"integer", "decimal", "float32", "float64", *TEMPORAL},
    "exclusiveMax": {"integer", "decimal", "float32", "float64", *TEMPORAL},
    "minLength": {"string", "bytes"},
    "maxLength": {"string", "bytes"},
    "pattern": {"string"},
    "enumValues": {
        "boolean",
        "integer",
        "decimal",
        "float32",
        "float64",
        "string",
        "bytes",
        "date",
        "datetime",
        "duration",
        "uuid",
    },
    "nonEmpty": {"string", "bytes", "sequence", "map"},
    "unique": {"sequence"},
    "format": {"string"},
}


# Contract 2.0.0 construct kinds are module data (FR-142): a kind is a core
# string or a `{module, name}` object whose declaration the document's
# `constructs` table carries. A record and any construct kind may carry
# relationships and operations. What a declaration requires of a type of its
# kind is data too, so the schema stage below reads it from the vocabulary.


def _is_edge_kind(kind: Any) -> bool:
    return kind == "record" or isinstance(kind, dict)


def _kind_name(kind: Any) -> str:
    """A core kind, or a construct kind's `name`."""
    if isinstance(kind, dict):
        return str(kind.get("name"))
    return str(kind)


def _diag(code: str, path: str, message: str) -> dict[str, str]:
    return {"code": code, "path": path, "message": message}


def _objects(value: Any) -> list[dict[str, Any]]:
    return (
        [item for item in value if isinstance(item, dict)]
        if isinstance(value, list)
        else []
    )


class TypeIndex(dict[str, dict[str, Any]]):
    """A document's types by identity, aware of which construct kinds are aliases."""

    alias_kinds: frozenset[tuple[Any, Any]] = frozenset()
    construct_shapes: dict[tuple[Any, Any], str]


def type_index(document: dict[str, Any]) -> TypeIndex:
    """The document's types by identity. A type whose construct declaration has
    the ``alias`` shape resolves through its ``target`` as a core alias does."""
    index = TypeIndex(
        {
            str(definition.get("identity")): definition
            for definition in _objects(document.get("types"))
        }
    )
    index.alias_kinds = frozenset(
        (entry["kind"].get("module"), entry["kind"].get("name"))
        for entry in _objects(document.get("constructs"))
        if isinstance(entry.get("kind"), dict)
        and isinstance(entry.get("construct"), dict)
        and entry["construct"].get("shape") == "alias"
    )
    index.construct_shapes = {
        (entry["kind"].get("module"), entry["kind"].get("name")): entry["construct"][
            "shape"
        ]
        for entry in _objects(document.get("constructs"))
        if isinstance(entry.get("kind"), dict)
        and isinstance(entry.get("construct"), dict)
        and isinstance(entry["construct"].get("shape"), str)
    }
    return index


def _is_alias(types: dict[str, dict[str, Any]], definition: dict[str, Any]) -> bool:
    """Whether a type is a core alias, or a construct of the alias shape."""
    kind = definition.get("kind")
    if kind == "alias":
        return True
    if not isinstance(kind, dict):
        return False
    alias_kinds = getattr(types, "alias_kinds", frozenset())
    return (kind.get("module"), kind.get("name")) in alias_kinds


def _option_target(
    types: dict[str, dict[str, Any]], reference: Any
) -> tuple[str, dict[str, Any] | None] | None:
    """Follow only type aliases, terminating on cycles without a depth cap."""
    visited = set()
    while isinstance(reference, str) and reference not in visited:
        visited.add(reference)
        node = types.get(reference)
        if node is None or not _is_alias(types, node):
            return reference, node
        reference = node.get("target")
    return None


def _check_option_inner(
    definition: dict[str, Any],
    path: str,
    types: dict[str, dict[str, Any]],
    out: list[dict[str, str]],
) -> None:
    """FR-148: an option's inner is a resolved, non-option value type."""
    inner = definition.get("inner")
    if not isinstance(inner, str):
        return  # The published schema owns inner's shape.
    terminal = _option_target(types, inner)
    reference, node = terminal if terminal else (None, None)
    kind = node.get("kind") if node else None
    shape = None
    if isinstance(kind, dict):
        shape = getattr(types, "construct_shapes", {}).get(
            (kind.get("module"), kind.get("name"))
        )
    code = None
    if (
        inner.startswith(NATIVE_PREFIX) and _native_scalar(inner) is None
    ) or reference == "ix://filament/native/Clock":
        code = "INVALID_OPTION_INNER"
    elif _native_scalar(inner) is not None:
        return
    elif inner.startswith("ix://filament/unit/"):
        parts = inner.removeprefix("ix://filament/unit/").split("/")
        if not (
            parts
            and re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", parts[-1])
            and all(
                re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*|[a-z0-9][a-z0-9._-]*", part)
                for part in parts[:-1]
            )
        ):
            code = "UNRESOLVED_TYPE_REF"
    elif inner not in types:
        code = "UNRESOLVED_OPTION_INNER"
    elif kind == "option" or shape in {
        "namespace",
        "state_machine",
        "interface",
        "sequence",
    }:
        code = "INVALID_OPTION_INNER"
    if code:
        out.append(
            _diag(
                f"agent-ix.semantic-ir.{code}",
                f"{path}.inner",
                "an option inner must name a non-option value type",
            )
        )


def resolve_kind(
    types: dict[str, dict[str, Any]],
    fields: dict[str, dict[str, Any]],
    type_ref: Any,
    seen: set[str] | None = None,
    allow_field: bool = True,
) -> tuple[str, str | None] | None:
    """What `type_ref` resolves to: a native type reference; a document type,
    through the alias chain; or, only when `allow_field` is set, a field or
    param through its own `typeRef` (gap 1 of FCD #199/#200: a constrained
    field keeps its constraints inline, with no alias node between them, so
    `appliesTo` may name a field directly). A field or param's own `typeRef`
    must resolve against type nodes or native names only — a field identity
    used as a value's typeRef is not a definition and is refused (finding 8
    of the FCD #199/#200 review), so `_check_field` and the operation-return
    check call this with `allow_field=False`."""
    seen = seen or set()
    if not isinstance(type_ref, str) or type_ref in seen:
        return None
    native = _native_scalar(type_ref)
    if native is not None:
        return ("scalar", native)
    # The native clock is a place that holds no value (FR-146): it resolves to
    # no definition and no scalar.
    if type_ref == "ix://filament/native/Clock":
        return ("clock", None)
    seen.add(type_ref)
    if allow_field and type_ref in fields:
        return resolve_kind(
            types, fields, fields[type_ref].get("typeRef"), seen, allow_field
        )
    if type_ref not in types:
        return None
    definition = types[type_ref]
    if _is_alias(types, definition):
        return resolve_kind(types, fields, definition.get("target"), seen, False)
    scalar = definition.get("scalar")
    return (
        _kind_name(definition.get("kind")),
        scalar if isinstance(scalar, str) else None,
    )


def _field_index(types: dict[str, dict[str, Any]]) -> dict[str, dict[str, Any]]:
    """Every field or operation param in the document, by its own identity."""
    index: dict[str, dict[str, Any]] = {}
    for definition in types.values():
        for field in _objects(definition.get("fields")):
            identity = field.get("identity")
            if isinstance(identity, str):
                index[identity] = field
        for operation in _objects(definition.get("operations")):
            for param in _objects(operation.get("params")):
                identity = param.get("identity")
                if isinstance(identity, str):
                    index[identity] = param
    return index


_INTEGER_LITERAL = re.compile(r"^(0|-?[1-9][0-9]*)$")
_DECIMAL_LITERAL = re.compile(r"^(0|-?(0\.[0-9]*[1-9]|[1-9][0-9]*(\.[0-9]*[1-9])?))$")
_EXACT_NUMERIC_SCALARS = {"integer", "decimal", "float32", "float64"}


def _decimal_policy(
    types: dict[str, dict[str, Any]],
    fields: dict[str, dict[str, Any]],
    type_ref: Any,
    seen: set[str] | None = None,
) -> dict[str, Any] | None:
    seen = seen or set()
    if not isinstance(type_ref, str) or type_ref in seen:
        return None
    seen.add(type_ref)
    node = fields.get(type_ref) or types.get(type_ref)
    if not isinstance(node, dict):
        return None
    policy = node.get("decimal")
    if isinstance(policy, dict):
        return policy
    if _is_alias(types, node):
        return _decimal_policy(types, fields, node.get("target"), seen)
    if type_ref in fields:
        return _decimal_policy(types, fields, node.get("typeRef"), seen)
    return None


def _exact_numeric_admitted(
    scalar: str | None, value: Any, policy: dict[str, Any] | None
) -> bool:
    if scalar == "integer":
        if not isinstance(value, str) or not _INTEGER_LITERAL.fullmatch(value):
            return False
        try:
            return -(2**127) <= int(value) <= 2**127 - 1
        except ValueError:
            return False
    if scalar == "decimal":
        if (
            not isinstance(value, str)
            or not _DECIMAL_LITERAL.fullmatch(value)
            or not isinstance(policy, dict)
        ):
            return False
        unsigned = value[1:] if value.startswith("-") else value
        whole, _, fraction = unsigned.partition(".")
        integer_digits = 0 if whole == "0" else len(whole)
        return (
            integer_digits <= policy["precision"] - policy["scale"]
            and len(fraction) <= policy["scale"]
        )
    if scalar == "float64":
        return (
            isinstance(value, (int, float))
            and not isinstance(value, bool)
            and value == value
            and value not in {float("inf"), float("-inf")}
        )
    if scalar == "float32":
        if not isinstance(value, (int, float)) or isinstance(value, bool):
            return False
        try:
            binary64 = float(value)
            if not math.isfinite(binary64):
                return False
            binary32 = struct.unpack(">f", struct.pack(">f", binary64))[0]
        except (OverflowError, ValueError, struct.error):
            return False
        return math.isfinite(binary32) and binary32 == binary64
    if scalar == "boolean":
        return isinstance(value, bool)
    return isinstance(value, str)


def _check_multiplicity(
    value: Any, path: str, out: list[dict[str, str]]
) -> dict[str, Any] | None:
    if not isinstance(value, dict):
        return None
    lower = value.get("lower")
    upper = value.get("upper")
    if not isinstance(lower, int) or isinstance(lower, bool) or lower < 0:
        out.append(
            _diag(
                "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                f"{path}.lower",
                "lower must be >= 0",
            )
        )
        return None
    if upper is not None and (
        not isinstance(upper, int) or isinstance(upper, bool) or upper < lower
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                f"{path}.upper",
                "upper must be >= lower",
            )
        )
        return None
    # Owner ruling (2026-09-19T15:39:32Z) on FCD #199: every multiplicity
    # carries both `ordered` and `unique` as required booleans, checked here
    # rather than left to a schema pass that may not have run.
    if not isinstance(value.get("ordered"), bool) or not isinstance(
        value.get("unique"), bool
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.INVALID_MULTIPLICITY",
                path,
                "ordered and unique are required booleans on every multiplicity",
            )
        )
        return None
    return value


def _check_field(
    field: dict[str, Any],
    path: str,
    version: str,
    types: dict[str, dict[str, Any]],
    fields: dict[str, dict[str, Any]],
    out: list[dict[str, str]],
) -> None:
    terminal = _option_target(types, field.get("typeRef"))
    multiplicity = field.get("multiplicity")
    if (
        field.get("presence") == "optional"
        and isinstance(multiplicity, dict)
        and multiplicity.get("lower") == 1
        and multiplicity.get("upper") == 1
        and terminal
        and terminal[1]
        and terminal[1].get("kind") == "option"
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.INVALID_OPTION_PRESENCE",
                f"{path}.presence",
                "optional presence on a single option would nest options",
            )
        )
    resolved = resolve_kind(types, fields, field.get("typeRef"), allow_field=False)
    named = field.get("typeRef")
    if resolved is None and not (
        isinstance(named, str) and named in types and _is_alias(types, types[named])
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                f"{path}.typeRef",
                "typeRef does not resolve",
            )
        )
    # FR-144: a decimal policy applies only to a decimal subject. A field that
    # carries one over a walk that reaches no decimal scalar raises
    # DECIMAL_POLICY_CONFLICT at that policy; a clock member is the clock
    # rule's, and a walk that resolves to nothing is the alias rule's.
    if (
        isinstance(field.get("decimal"), dict)
        and resolved is not None
        and resolved[0] != "clock"
        and resolved != ("scalar", "decimal")
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                f"{path}.decimal",
                "a decimal policy applies only to a decimal subject",
            )
        )
    if resolved == ("scalar", "decimal"):
        # FR-144: a resolution walk ending at a decimal scalar passes exactly one
        # node carrying `decimal`.
        sites = [f"{path}.decimal"] if isinstance(field.get("decimal"), dict) else []
        current, seen = field.get("typeRef"), set()
        while isinstance(current, str) and current not in seen:
            seen.add(current)
            node = types.get(current)
            if node is None:
                break
            if isinstance(node.get("decimal"), dict):
                position = [i for i, d in enumerate(types.values()) if d is node]
                sites.append(f"types.{position[0]}.decimal" if position else path)
            current = node.get("target") if _is_alias(types, node) else None
        if not sites:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING",
                    path,
                    "a decimal subject carries a decimal policy",
                )
            )
        elif len(sites) > 1 and not any(
            d["code"].endswith(".DECIMAL_POLICY_CONFLICT") and d["path"] == sites[0]
            for d in out
        ):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                    sites[0],
                    "a decimal resolution walk carries more than one policy",
                )
            )
    if "multiplicity" not in field:
        # fcd#179: 2.0.0 is the only contract, and its schema requires
        # `multiplicity` on every field, so a document reaching this reader
        # without one is always in violation (no version branch left).
        # Refused, not defaulted: no fallback value is computed for it.
        out.append(
            _diag(
                "agent-ix.semantic-ir.MISSING_MULTIPLICITY",
                f"{path}.multiplicity",
                f"{version} requires multiplicity",
            )
        )
    else:
        _check_multiplicity(field["multiplicity"], f"{path}.multiplicity", out)
    # fcd#179 deleted `PRESENCE_MULTIPLICITY_MISMATCH`, the contract `1.1.0`
    # rule that re-derived `presence` from `multiplicity` and reported a
    # disagreement; contract `2.0.0` authors `presence` independently
    # (FR-106) and enforces no agreement between the two.
    if "unit" in field:
        unit = field["unit"]
        if not isinstance(unit, str) or not unit:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.INVALID_UNIT",
                    f"{path}.unit",
                    "unit must be a non-empty symbol",
                )
            )
        elif resolved is not None and resolved[0] not in {"scalar", "clock"}:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNIT_ON_NON_SCALAR",
                    f"{path}.unit",
                    "unit needs a scalar",
                )
            )
    # A clock member is not nullable and carries no default, unit, decimal
    # policy or text profile (FR-146, "Clock members").
    if resolved is not None and resolved[0] == "clock":
        broken = [
            member
            for member, present in (
                ("nullable", field.get("nullable") is True),
                ("defaultKind", field.get("defaultKind", "none") != "none"),
                ("defaultValue", "defaultValue" in field),
                ("unit", "unit" in field),
                ("decimal", "decimal" in field),
                ("textProfile", "textProfile" in field),
            )
            if present
        ]
        for member in broken:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER",
                    f"{path}.{member}",
                    f"a clock member does not carry {member}",
                )
            )
    # A constrained field keeps its constraints inline, with no alias node
    # between them (gap 1 of FCD #199/#200); each one's `appliesTo` already
    # names this field's own identity, so `resolve_kind` resolves it through
    # the `fields` branch above, the same as a type-level constraint.
    own = _objects(field.get("constraints"))
    if resolved is not None and resolved[0] == "clock" and own:
        out.append(
            _diag(
                "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER",
                f"{path}.constraints",
                "a clock member carries no constraints",
            )
        )
        own = []
    for index, constraint in enumerate(own):
        _check_constraint(constraint, f"{path}.constraints.{index}", types, fields, out)
    if "defaultValue" in field and resolved is not None:
        value = field.get("defaultValue")
        scalar = resolved[1] if resolved[0] == "scalar" else None
        # The shape of a default is the member's whatever its subject: a member
        # whose upper bound is absent or above 1 holds an array none of whose
        # elements is null, and a single-valued member holds no array.
        upper = (field.get("multiplicity") or {}).get("upper")
        many = not (isinstance(upper, int) and upper <= 1)
        shape_broken = value is not None and (
            (not isinstance(value, list) or any(item is None for item in value))
            if many
            else isinstance(value, list) and scalar is not None
        )
        values = value if many and isinstance(value, list) else [value]
        # `any` defaults are deliberately uninterpreted JSON. Exact scalar
        # admission applies only after the field resolves to a concrete
        # value domain; inspecting an arbitrary object here would reject a
        # valid semantic default merely because one nested value is numeric.
        broken = (
            value is not None
            and scalar in _EXACT_NUMERIC_SCALARS
            and not all(
                _exact_numeric_admitted(
                    scalar,
                    item,
                    (
                        field.get("decimal")
                        if isinstance(field.get("decimal"), dict)
                        else _decimal_policy(types, fields, field.get("typeRef"))
                    ),
                )
                for item in values
            )
        )
        if broken or shape_broken:
            out.append(
                _diag(
                    (
                        "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128"
                        if any(_integer_outside_i128(item) for item in values)
                        else "agent-ix.semantic-ir.INVALID_DEFAULT_VALUE"
                    ),
                    f"{path}.defaultValue",
                    "the default value is outside the exact scalar wire domain",
                )
            )


def _check_constraint(
    constraint: dict[str, Any],
    path: str,
    types: dict[str, dict[str, Any]],
    fields: dict[str, dict[str, Any]],
    out: list[dict[str, str]],
) -> None:
    keyword = str(constraint.get("keyword"))
    allowed = APPLICABILITY.get(keyword)
    if allowed is None:
        out.append(
            _diag(
                "agent-ix.semantic-ir.UNKNOWN_CONSTRAINT_KEYWORD",
                f"{path}.keyword",
                f"unknown keyword {keyword}",
            )
        )
        return
    applies = constraint.get("appliesTo")
    owner = fields.get(applies) if isinstance(applies, str) else None
    resolved = resolve_kind(types, fields, applies)
    # A subject naming a declared alias is not itself unresolved: the alias
    # `target` that ends the chain at nothing carries the finding.
    if (
        resolved is None
        and isinstance(applies, str)
        and applies in types
        and (types[applies].get("kind") == "alias")
    ):
        return
    # A member's own constraint over a type that resolves to nothing reports
    # nothing: the alias or the member's own type reference carries the finding.
    if (
        resolved is None
        and owner is not None
        and any(item is constraint for item in _objects(owner.get("constraints")))
    ):
        return
    # A subject naming a field or parameter belongs in that member's own list.
    if resolved is None or (
        owner is not None
        and not any(item is constraint for item in _objects(owner.get("constraints")))
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                f"{path}.appliesTo",
                "appliesTo does not resolve",
            )
        )
        return
    kind, scalar = resolved
    if resolved == ("scalar", "decimal"):
        # FR-144: a resolution walk ending at a decimal scalar passes exactly one
        # node carrying `decimal`.
        sites = (
            [f"{path.rsplit('.constraints.', 1)[0]}.decimal"]
            if owner is not None and isinstance(owner.get("decimal"), dict)
            else []
        )
        current, seen = owner.get("typeRef") if owner is not None else applies, set()
        while isinstance(current, str) and current not in seen:
            seen.add(current)
            node = types.get(current)
            if node is None:
                break
            if isinstance(node.get("decimal"), dict):
                position = [i for i, d in enumerate(types.values()) if d is node]
                sites.append(f"types.{position[0]}.decimal" if position else path)
            current = node.get("target") if _is_alias(types, node) else None
        if not sites:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING",
                    path,
                    "a decimal constraint carries a decimal policy",
                )
            )
        elif len(sites) > 1 and not any(
            d["code"].endswith(".DECIMAL_POLICY_CONFLICT") and d["path"] == sites[0]
            for d in out
        ):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                    sites[0],
                    "a decimal resolution walk carries more than one policy",
                )
            )
    if kind == "clock":
        # A clock member holds no constraint of its own; a clock subject is
        # bounded only by `min` and `max` with a canonical non-negative
        # rational (FR-146, "Clock members").
        if owner is not None:
            return
        bound = (
            constraint["operands"].get("value")
            if isinstance(constraint.get("operands"), dict)
            else None
        )
        parts = bound.split("/") if isinstance(bound, str) else []
        code = None
        if keyword not in {"min", "max"}:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
                    f"{path}.keyword",
                    f"{keyword} does not apply to a clock",
                )
            )
            return
        if not 1 <= len(parts) <= 2 or not all(
            _INTEGER_LITERAL.match(part) for part in parts
        ):
            code = "INVALID_OPERAND"
        elif any(_integer_outside_i128(part) for part in parts):
            code = "INTEGER_OUTSIDE_I128"
        elif int(parts[0]) < 0 or (
            len(parts) == 2
            and (
                int(parts[0]) == 0
                or int(parts[1]) < 2
                or math.gcd(int(parts[0]), int(parts[1])) != 1
            )
        ):
            code = "INVALID_OPERAND"
        if code is not None:
            out.append(
                _diag(
                    f"agent-ix.semantic-ir.{code}",
                    f"{path}.operands.value",
                    "a clock bound is a canonical non-negative rational string",
                )
            )
        return
    subject = scalar if kind == "scalar" and scalar else kind
    if subject not in allowed:
        out.append(
            _diag(
                "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
                path,
                f"{keyword} does not apply to {subject}",
            )
        )
        return
    operands = (
        constraint.get("operands")
        if isinstance(constraint.get("operands"), dict)
        else {}
    )
    if keyword == "pattern":
        # Python's ``re`` stands in for ecma-262 here; the dialects differ on
        # some constructs, so a disagreement with the TypeScript reader on a
        # pattern case is a real finding, not noise (SR-035 FND-122).
        try:
            re.compile(str(operands.get("regex")))
        except re.error as error:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.INVALID_PATTERN",
                    f"{path}.operands.regex",
                    str(error),
                )
            )
    if keyword in BOUNDS and kind == "scalar" and subject in allowed:
        value = operands.get("value")
        ok = _exact_numeric_admitted(
            scalar,
            value,
            _decimal_policy(types, fields, constraint.get("appliesTo")),
        )
        if not ok:
            out.append(
                _diag(
                    (
                        "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128"
                        if scalar == "integer" and _integer_outside_i128(value)
                        else "agent-ix.semantic-ir.INVALID_OPERAND"
                    ),
                    f"{path}.operands.value",
                    (
                        f"{keyword} operand /operands/value {value} is outside "
                        "the exact i128 domain "
                        "[-170141183460469231731687303715884105728, "
                        "170141183460469231731687303715884105727]"
                        if scalar == "integer" and _integer_outside_i128(value)
                        else "operand type does not match the scalar"
                    ),
                )
            )
    if keyword == "enumValues" and kind == "scalar":
        enum_values = operands.get("values", [])
        if not isinstance(enum_values, list):
            enum_values = []
        for index, value in enumerate(enum_values):
            if (
                scalar in _EXACT_NUMERIC_SCALARS | {"boolean"}
            ) and not _exact_numeric_admitted(
                scalar,
                value,
                _decimal_policy(types, fields, constraint.get("appliesTo")),
            ):
                out.append(
                    _diag(
                        (
                            "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128"
                            if scalar == "integer" and _integer_outside_i128(value)
                            else "agent-ix.semantic-ir.INVALID_OPERAND"
                        ),
                        f"{path}.operands.values.{index}",
                        (
                            f"enum value /operands/values/{index} {value} is outside "
                            "the exact i128 domain "
                            "[-170141183460469231731687303715884105728, "
                            "170141183460469231731687303715884105727]"
                            if scalar == "integer" and _integer_outside_i128(value)
                            else "an enum value is outside the exact scalar wire domain"
                        ),
                    )
                )


def _integer_outside_i128(value: Any) -> bool:
    if not isinstance(value, str) or not _INTEGER_LITERAL.fullmatch(value):
        return False
    try:
        return not (-(2**127) <= int(value) <= 2**127 - 1)
    except ValueError:
        return False


def _check_type(
    definition: dict[str, Any],
    path: str,
    version: str,
    types: dict[str, dict[str, Any]],
    fields: dict[str, dict[str, Any]],
    exports: set[str],
    out: list[dict[str, str]],
) -> None:
    target = definition.get("target")
    if _is_alias(types, definition) and isinstance(target, str):
        # An alias is at fault only for its own `target`: it names no declared
        # type, or the chain from it returns to it. An alias that leads into a
        # cycle, and a position that names one, is not.
        fault, seen, current = None, set(), target
        if not (
            target == "ix://filament/native/Clock"
            or target.startswith("ix://filament/unit/")
            or _native_scalar(target) is not None
        ):
            if target not in types:
                fault = "UNRESOLVED_TYPE_REF"
            while fault is None and current not in seen:
                if current == definition.get("identity"):
                    fault = "ALIAS_CYCLE"
                    break
                seen.add(current)
                following = types.get(current)
                if following is None or not _is_alias(types, following):
                    break
                current = following.get("target")
        if fault is not None:
            out.append(
                _diag(
                    f"agent-ix.semantic-ir.{fault}",
                    f"{path}.target",
                    "an alias target resolves to a declared type",
                )
            )
    if isinstance(definition.get("decimal"), dict):
        # FR-144: a type definition applies its policy only to a decimal
        # subject; an alias is judged by the walk from its `target`.
        # An alias over a unit is a type that is no decimal scalar.
        end = _option_target(types, target) if _is_alias(types, definition) else None
        reached = (
            ("quantity", None)
            if end and end[0].startswith("ix://filament/unit/")
            else resolve_kind(types, fields, target, allow_field=False)
            if _is_alias(types, definition)
            else (
                _kind_name(definition.get("kind")),
                definition.get("scalar"),
            )
        )
        if reached is not None and reached != ("scalar", "decimal"):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                    f"{path}.decimal",
                    "a decimal policy applies only to a decimal subject",
                )
            )
    member = {"sequence": "items", "map": "values"}.get(
        _kind_name(definition.get("kind"))
    )
    element = definition.get(member) if member else None
    if (
        isinstance(element, str)
        and element not in types
        and element != "ix://filament/native/Clock"
        and not element.startswith("ix://filament/unit/")
        and _native_scalar(element) is None
    ):
        out.append(
            _diag(
                "agent-ix.semantic-ir.UNRESOLVED_ELEMENT_TYPE",
                f"{path}.{member}",
                "an element type resolves to a declared type",
            )
        )
    keys = definition.get("keys")
    if _kind_name(definition.get("kind")) == "map" and isinstance(keys, str):
        # A map's `keys` names a declared type that is a scalar key type; a
        # chain that ends at nothing or closes a cycle is the alias rule's.
        current, walked, verdict = keys, set(), None
        while current not in walked:
            walked.add(current)
            if current.startswith("ix://filament/unit/"):
                break
            if current.startswith(NATIVE_PREFIX):
                if current[len(NATIVE_PREFIX) :] not in (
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
                ):
                    verdict = "INVALID_MAP_KEY"
                break
            named = types.get(current)
            if named is None:
                verdict = "UNRESOLVED_MAP_KEY" if len(walked) == 1 else None
                break
            if _is_alias(types, named):
                if not isinstance(named.get("target"), str):
                    break
                current = named["target"]
                continue
            kind = named.get("kind")
            if not isinstance(kind, dict) and not (
                kind == "enum"
                or (kind == "scalar" and named.get("scalar") in {"integer", "string"})
                or (
                    kind == "union"
                    and isinstance(named.get("variants"), list)
                    and all("payloadType" not in v for v in _objects(named["variants"]))
                )
            ):
                verdict = "INVALID_MAP_KEY"
            break
        if verdict is not None:
            out.append(
                _diag(
                    f"agent-ix.semantic-ir.{verdict}",
                    f"{path}.keys",
                    "a map key is a declared scalar key type",
                )
            )
    for index, variant in enumerate(_objects(definition.get("variants"))):
        payload = variant.get("payloadType")
        if (
            isinstance(payload, str)
            and payload not in types
            and payload != "ix://filament/native/Clock"
            and not payload.startswith("ix://filament/unit/")
            and _native_scalar(payload) is None
        ):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNRESOLVED_VARIANT_PAYLOAD",
                    f"{path}.variants.{index}.payloadType",
                    "a variant payload type resolves to a declared type",
                )
            )
    if definition.get("kind") == "option":
        _check_option_inner(definition, path, types, out)
    if definition.get("kind") == "reference":
        terminal = _option_target(types, definition.get("target"))
        if terminal and terminal[1] and terminal[1].get("kind") == "option":
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                    f"{path}.target",
                    "a reference cannot name an option value type",
                )
            )
    walks = [
        (definition.get(member), f"{path}.{member}")
        for kind, member in (
            ("sequence", "items"),
            ("map", "values"),
            ("reference", "target"),
        )
        if definition.get("kind") == kind
    ]
    walks += [
        (variant.get("payloadType"), f"{path}.variants.{index}.payloadType")
        for index, variant in enumerate(_objects(definition.get("variants")))
    ]
    walks += [
        (position.get("typeRef"), f"{path}.positions.{index}.typeRef")
        for index, position in enumerate(_objects(definition.get("positions")))
    ]
    walks += [
        (
            operation["returns"].get("typeRef"),
            f"{path}.operations.{index}.returns",
        )
        for index, operation in enumerate(_objects(definition.get("operations")))
        if isinstance(operation.get("returns"), dict)
    ]
    for start, site in walks:
        if not isinstance(start, str):
            continue
        returned = [
            operation["returns"]
            for index, operation in enumerate(_objects(definition.get("operations")))
            if isinstance(operation.get("returns"), dict)
            and site == f"{path}.operations.{index}.returns"
        ]
        # FR-144: a resolution walk from the start that ends at a decimal scalar
        # passes exactly one node carrying `decimal`.
        # An operation result carries its own policy on the `returns` object.
        current, seen, ends = start, set(), False
        sites = [
            f"{site}.decimal" for r in returned if isinstance(r.get("decimal"), dict)
        ]
        while isinstance(current, str) and current not in seen:
            seen.add(current)
            if _native_scalar(current) is not None:
                ends = _native_scalar(current) == "decimal"
                break
            node = types.get(current)
            if node is None:
                break
            if isinstance(node.get("decimal"), dict):
                position = [i for i, d in enumerate(types.values()) if d is node]
                sites.append(f"types.{position[0]}.decimal" if position else path)
            if _is_alias(types, node):
                current = node.get("target")
                continue
            ends = node.get("kind") == "scalar" and node.get("scalar") == "decimal"
            break
        if ends and not sites:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING",
                    site,
                    "a decimal subject carries a decimal policy",
                )
            )
        elif (
            ends
            and len(sites) > 1
            and not any(
                d["code"].endswith(".DECIMAL_POLICY_CONFLICT") and d["path"] == sites[0]
                for d in out
            )
        ):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                    sites[0],
                    "a decimal resolution walk carries more than one policy",
                )
            )
    is_record = _is_edge_kind(definition.get("kind"))
    for index, field in enumerate(_objects(definition.get("fields"))):
        _check_field(field, f"{path}.fields.{index}", version, types, fields, out)
    for index, constraint in enumerate(_objects(definition.get("constraints"))):
        _check_constraint(constraint, f"{path}.constraints.{index}", types, fields, out)
    if not is_record and ("relationships" in definition or "operations" in definition):
        out.append(
            _diag(
                "agent-ix.semantic-ir.NODES_ON_NON_RECORD",
                path,
                "relationships/operations need a record",
            )
        )
    clause_ids: set[str] = set()
    for index, clause in enumerate(_objects(definition.get("clauses"))):
        clause_id = str(clause.get("clauseId"))
        if clause_id in clause_ids:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID",
                    f"{path}.clauses.{index}.clauseId",
                    "duplicate clauseId",
                )
            )
        clause_ids.add(clause_id)
        language = str(clause.get("language"))
        if language not in CORE_LANGUAGES and not NAMESPACED.match(language):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNKNOWN_CLAUSE_LANGUAGE",
                    f"{path}.clauses.{index}.language",
                    "bare unknown language",
                )
            )
        origin = clause.get("origin")
        if (
            isinstance(origin, dict)
            and "source" in origin
            and clause.get("sourceSpan") is None
        ):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.MISSING_SOURCE_SPAN",
                    f"{path}.clauses.{index}.sourceSpan",
                    "source clause needs a span",
                )
            )
    for index, relationship in enumerate(_objects(definition.get("relationships"))):
        source_end = relationship.get("sourceEnd")
        source_end = source_end if isinstance(source_end, dict) else {}
        target_end = relationship.get("targetEnd")
        target_end = target_end if isinstance(target_end, dict) else {}
        target = str(target_end.get("type"))
        if target not in types and target not in exports:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET",
                    f"{path}.relationships.{index}.targetEnd.type",
                    "target does not resolve",
                )
            )
        source_type = source_end.get("type")
        if source_type is not None and source_type != definition.get("identity"):
            out.append(
                _diag(
                    "agent-ix.semantic-ir.INVALID_RELATIONSHIP_SOURCE",
                    f"{path}.relationships.{index}.sourceEnd.type",
                    "sourceEnd must name the owning type's own identity",
                )
            )
        if str(relationship.get("category")) not in CATEGORIES:
            out.append(
                _diag(
                    "agent-ix.semantic-ir.UNKNOWN_EDGE_CATEGORY",
                    f"{path}.relationships.{index}.category",
                    "category outside FR-040",
                )
            )
        _check_multiplicity(
            source_end.get("multiplicity"),
            f"{path}.relationships.{index}.sourceEnd.multiplicity",
            out,
        )
        _check_multiplicity(
            target_end.get("multiplicity"),
            f"{path}.relationships.{index}.targetEnd.multiplicity",
            out,
        )
    for index, operation in enumerate(_objects(definition.get("operations"))):
        names: set[str] = set()
        for param_index, param in enumerate(_objects(operation.get("params"))):
            name = str(param.get("name"))
            if name in names:
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.DUPLICATE_PARAM",
                        f"{path}.operations.{index}.params.{param_index}.name",
                        "duplicate param",
                    )
                )
            names.add(name)
            _check_field(
                param,
                f"{path}.operations.{index}.params.{param_index}",
                version,
                types,
                fields,
                out,
            )
        returns = operation.get("returns")
        if isinstance(returns, dict):
            named = returns.get("typeRef")
            if resolve_kind(
                types, fields, named, allow_field=False
            ) is None and not (
                isinstance(named, str)
                and named in types
                and _is_alias(types, types[named])
            ):
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                        f"{path}.operations.{index}.returns.typeRef",
                        "returns does not resolve",
                    )
                )
            result = resolve_kind(
                types, fields, returns.get("typeRef"), allow_field=False
            )
            if (
                isinstance(returns.get("decimal"), dict)
                and result is not None
                and result != ("scalar", "decimal")
            ):
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
                        f"{path}.operations.{index}.returns.decimal",
                        "a decimal policy applies only to a decimal subject",
                    )
                )
            if (
                result is not None
                and result[0] == "clock"
                and (returns.get("nullable") is True)
            ):
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER",
                        f"{path}.operations.{index}.returns.nullable",
                        "a clock result is not nullable",
                    )
                )
            _check_multiplicity(
                returns.get("multiplicity"),
                f"{path}.operations.{index}.returns.multiplicity",
                out,
            )
        # FR-141: `filament` is the one checked clause language; an inline clause
        # in any other admitted language is carried unchecked (an advisory).
        for side in ("pre", "post"):
            bound = operation.get(side) if isinstance(operation.get(side), list) else []
            for clause_index, clause in enumerate(bound):
                if isinstance(clause, dict) and clause.get("language") != "filament":
                    out.append(
                        _diag(
                            "agent-ix.semantic-ir.CLAUSE_LANGUAGE_UNCHECKED",
                            f"{path}.operations.{index}.{side}.{clause_index}.language",
                            "carried unchecked",
                        )
                    )
        for side in ("pre", "post"):
            refs = operation.get(side) if isinstance(operation.get(side), list) else []
            for ref_index, ref in enumerate(refs):
                if not isinstance(ref, dict) and str(ref) not in clause_ids:
                    out.append(
                        _diag(
                            "agent-ix.semantic-ir.DANGLING_CLAUSE_REF",
                            f"{path}.operations.{index}.{side}.{ref_index}",
                            "absent clauseId",
                        )
                    )
    for label in ("relationships", "operations", "clauses"):
        identities: set[str] = set()
        for index, entry in enumerate(_objects(definition.get(label))):
            identity = str(entry.get("identity"))
            if identity in identities:
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
                        f"{path}.{label}.{index}.identity",
                        "duplicate identity",
                    )
                )
            identities.add(identity)


def _check_composite_cycles(
    types: dict[str, dict[str, Any]], out: list[dict[str, str]]
) -> None:
    order = list(types.keys())
    edges: dict[str, list[tuple[str, str]]] = {}
    for index, identity in enumerate(order):
        edges[identity] = [
            (
                str(
                    relationship["targetEnd"].get("type")
                    if isinstance(relationship.get("targetEnd"), dict)
                    else None
                ),
                f"types.{index}.relationships.{rel_index}",
            )
            for rel_index, relationship in enumerate(
                _objects(types[identity].get("relationships"))
            )
            if relationship.get("composite") is True
        ]
    state: dict[str, str] = {}

    def visit(node: str) -> None:
        state[node] = "open"
        for target, path in edges.get(node, []):
            status = state.get(target)
            if status == "open":
                out.append(
                    _diag(
                        "agent-ix.semantic-ir.COMPOSITE_CYCLE",
                        path,
                        f"composite cycle at {target}",
                    )
                )
            elif status is None and target in edges:
                visit(target)
        state[node] = "done"

    for node in order:
        if node not in state:
            visit(node)


def read_semantic_ir(
    document: Any, lock_exports: set[str] | None = None
) -> list[dict[str, str]]:
    """Return construct admission and cross-field diagnostics.

    JSON Schema validity is checked separately. Construct admission depends on
    another document node, so it runs here before semantic rules as well.
    """
    if not isinstance(document, dict):
        return [_diag("agent-ix.semantic-ir.INVALID_DOCUMENT", "", "not an object")]
    out = construct_diagnostics(document)
    if out:
        return out
    version = str(document.get("contractVersion"))
    types = type_index(document)
    fields = _field_index(types)
    exports = set(lock_exports or ())
    for index, definition in enumerate(_objects(document.get("types"))):
        _check_type(definition, f"types.{index}", version, types, fields, exports, out)
    _check_composite_cycles(types, out)
    return out


def _jcs_number(value: int | float) -> str:
    """Render a binary64 number with ECMAScript's fixed/exponent cutoffs."""
    try:
        number = float(value)
    except OverflowError as error:
        raise ValueError("number is outside the RFC 8785 binary64 domain") from error
    if not math.isfinite(number):
        raise ValueError("non-finite number is not RFC 8785 JSON")
    if number == 0:
        return "0"

    shortest = repr(abs(number))
    mantissa, _, exponent = shortest.partition("e")
    before, dot, after = mantissa.partition(".")
    digits = before + (after if dot else "")
    decimal_place = len(before) + (int(exponent) if exponent else 0)
    leading = len(digits) - len(digits.lstrip("0"))
    digits = digits[leading:].rstrip("0")
    decimal_place -= leading
    scientific_exponent = decimal_place - 1

    if -6 <= scientific_exponent < 21:
        if decimal_place <= 0:
            rendered = "0." + "0" * -decimal_place + digits
        elif decimal_place >= len(digits):
            rendered = digits + "0" * (decimal_place - len(digits))
        else:
            rendered = digits[:decimal_place] + "." + digits[decimal_place:]
    else:
        rendered = digits[0]
        if len(digits) > 1:
            rendered += "." + digits[1:]
        rendered += f"e{scientific_exponent:+d}"
    return ("-" if number < 0 else "") + rendered


def _jcs_string(value: str) -> str:
    """RFC 8785 rejects unpaired UTF-16 surrogates in names and values."""
    index = 0
    scalars = []
    while index < len(value):
        code = ord(value[index])
        if 0xD800 <= code <= 0xDBFF:
            if index + 1 >= len(value) or not 0xDC00 <= ord(value[index + 1]) <= 0xDFFF:
                raise ValueError("unpaired UTF-16 surrogate is not RFC 8785 JSON")
            low = ord(value[index + 1])
            scalars.append(chr(0x10000 + ((code - 0xD800) << 10) + low - 0xDC00))
            index += 2
            continue
        if 0xDC00 <= code <= 0xDFFF:
            raise ValueError("unpaired UTF-16 surrogate is not RFC 8785 JSON")
        scalars.append(value[index])
        index += 1
    return json.dumps("".join(scalars), ensure_ascii=False)


def _utf16_key(value: str) -> tuple[int, ...]:
    encoded = value.encode("utf-16-be", "surrogatepass")
    return tuple(
        (encoded[index] << 8) | encoded[index + 1]
        for index in range(0, len(encoded), 2)
    )


def canonical(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return _jcs_number(value)
    if isinstance(value, str):
        return _jcs_string(value)
    if isinstance(value, list):
        return "[" + ",".join(canonical(item) for item in value) + "]"
    if isinstance(value, dict):
        return (
            "{"
            + ",".join(
                _jcs_string(key) + ":" + canonical(value[key])
                for key in sorted(value, key=_utf16_key)
            )
            + "}"
        )
    raise TypeError(f"value of type {type(value).__name__} is not RFC 8785 JSON")


def normalize(document: Any) -> str:
    """Normalized bytes materialize `nullable` as a literal boolean on every
    field and operation parameter, unconditionally on contractVersion.
    `multiplicity` and `presence` are schema-required and independently
    authored; neither is ever derived from the other here."""
    if not isinstance(document, dict):
        return canonical(document)
    copy_ = copy.deepcopy(document)
    copy_["canonicalization"] = {
        "algorithm": "rfc8785-v1",
    }

    def materialize(field: dict[str, Any]) -> None:
        field["nullable"] = field.get("nullable") is True

    for definition in _objects(copy_.get("types")):
        for field in _objects(definition.get("fields")):
            materialize(field)
        for operation in _objects(definition.get("operations")):
            for param in _objects(operation.get("params")):
                materialize(param)
    return canonical(copy_)


def _schema_validator() -> Any:
    from jsonschema import Draft202012Validator
    from referencing import Registry, Resource

    resources = []
    for path in sorted(SCHEMA_ROOT.glob("*.schema.json")):
        schema = json.loads(path.read_text())
        resources.append((schema["$id"], Resource.from_contents(schema)))
    registry = Registry().with_resources(resources)
    ir = json.loads((SCHEMA_ROOT / "semantic-ir.schema.json").read_text())
    return Draft202012Validator(ir, registry=registry)


VOCABULARY = json.loads((SCHEMA_ROOT / "construct-vocabulary.json").read_text())
MEMBER_DEFAULTS = {
    member["name"]: member["default"] for member in VOCABULARY["members"]
}
# A rule that states a cardinality: the member it names holds at least one item.
RULES_BY_NAME = {rule["name"]: rule for rule in VOCABULARY["rules"]}
NON_EMPTY_RULES = {
    rule["name"]: rule["member"]
    for rule in VOCABULARY["rules"]
    if rule.get("nonEmpty", False)
}


def _declaration_requirement(
    declaration: dict[str, Any], at: str
) -> tuple[str, str] | None:
    """The declaration integrity obligations beyond its JSON Schema shape."""
    members = declaration.get("members") or {}

    def presence(member: str) -> str:
        return members.get(member, MEMBER_DEFAULTS[member])

    for selected, requirements in (
        ("identity", VOCABULARY.get("identityRequirements", [])),
        ("shape", VOCABULARY.get("shapeRequirements", [])),
    ):
        for requirement in requirements:
            if declaration.get(selected) != requirement[selected]:
                continue
            member, required = requirement["member"], requirement["presence"]
            if presence(member) != required:
                return (
                    f"{at}.{selected}",
                    f"a {declaration[selected]} declaration requires "
                    f"{member} to be {required}",
                )
    for index, name in enumerate(declaration.get("rules") or []):
        rule = RULES_BY_NAME.get(name)
        if rule is None:
            continue  # Unknown rule names are rejected by the published schema.
        if presence(rule["member"]) != rule["presence"]:
            return (
                f"{at}.rules.{index}",
                f"the rule {name} requires {rule['member']} to be {rule['presence']}",
            )
    for member in declaration.get("references") or {}:
        if member in MEMBER_DEFAULTS and presence(member) == "forbidden":
            return (
                f"{at}.references.{member}",
                f"the reference {member} is to a member the declaration forbids",
            )
    return None


def construct_diagnostics(document: Any) -> list[dict[str, str]]:
    """Schema-stage construct obligations with stable codes and member paths.

    The published schema handles vocabulary shapes. These checks resolve kinds,
    enforce declaration integrity and apply member presence/cardinality data to
    type definitions; every declaration is checked regardless of use.
    """
    if not isinstance(document, dict) or document.get("contractVersion") != "2.0.0":
        return []
    out: list[dict[str, str]] = []

    def emit(path: str, message: str) -> None:
        out.append(_diag("agent-ix.semantic-ir.SCHEMA_VIOLATION", path, message))

    entries = [
        (entry.get("kind"), entry.get("construct") or {})
        for entry in _objects(document.get("constructs"))
    ]
    used: set[int] = set()
    seen: set[tuple[str, str]] = set()
    for index, (kind, declaration) in enumerate(entries):
        if isinstance(declaration, dict):
            defect = _declaration_requirement(
                declaration, f"constructs.{index}.construct"
            )
            if defect is not None:
                emit(*defect)
        if not isinstance(kind, dict):
            continue
        module, name = kind.get("module"), kind.get("name")
        if not isinstance(module, str) or not isinstance(name, str):
            continue
        key = (module, name)
        if key in seen:
            emit(
                f"constructs.{index}.kind",
                f"constructs declares the kind {module}/{name} once",
            )
        seen.add(key)

    for index, definition in enumerate(_objects(document.get("types"))):
        at = f"types.{index}"
        kind = definition.get("kind")
        if not isinstance(kind, dict):
            for name, default in MEMBER_DEFAULTS.items():
                if name == "target" and kind in ("alias", "reference"):
                    continue
                if default == "forbidden" and name in definition:
                    emit(f"{at}.{name}", "carried by a construct kind only")
            continue
        found = next(
            (
                position
                for position, (declared, _) in enumerate(entries)
                if isinstance(declared, dict)
                and (declared.get("module"), declared.get("name"))
                == (kind.get("module"), kind.get("name"))
            ),
            None,
        )
        if found is None:
            emit(f"{at}.kind", "names no constructs entry")
            continue
        used.add(found)
        declaration = entries[found][1]
        if (
            definition.get("scalar") == "rational"
            and declaration.get("meaning") != "filament.meaning.model.value-type/v1"
        ):
            emit(
                f"{at}.scalar",
                "the Rational scalar is carried by a value-type construct only",
            )
            if "unit" in definition:
                emit(
                    f"{at}.unit",
                    "a type-level unit is carried by a Rational value type only",
                )
        presences = declaration.get("members") or {}
        for name, default in MEMBER_DEFAULTS.items():
            presence = presences.get(name, default)
            if presence == "required" and name not in definition:
                emit(at, f"requires {name}")
            elif presence == "forbidden" and name in definition:
                emit(f"{at}.{name}", "forbidden")
        for rule in declaration.get("rules") or []:
            name = NON_EMPTY_RULES.get(rule)
            if name is not None and definition.get(name) == []:
                emit(f"{at}.{name}", "declares at least one")
        if definition.get("identityFields") == []:
            emit(f"{at}.identityFields", "names at least one field")
    for index, population in enumerate(_objects(document.get("populations"))):
        kind = population.get("kind")
        if not isinstance(kind, dict):
            continue
        found = next(
            (
                position
                for position, (declared, _) in enumerate(entries)
                if isinstance(declared, dict)
                and (declared.get("module"), declared.get("name"))
                == (kind.get("module"), kind.get("name"))
            ),
            None,
        )
        if found is None:
            emit(f"populations.{index}.kind", "names no constructs entry")
        else:
            used.add(found)
    for position, (declared, declaration) in enumerate(entries):
        if (
            isinstance(declared, dict)
            and position not in used
            and declared not in [earlier for earlier, _ in entries[:position]]
            and isinstance(declaration, dict)
            and declaration.get("meaning") != "filament.meaning.model.population/v1"
        ):
            emit(
                f"constructs.{position}.kind",
                "no type or population is of that kind",
            )
    return out


def construct_findings(document: Any) -> list[str]:
    """Readable schema findings; codes and member paths remain available separately."""
    return [
        f"{row['path']}: {row['message']}" for row in construct_diagnostics(document)
    ]


def schema_valid(validator: Any, document: Any) -> bool:
    return validator.is_valid(document) and not construct_findings(document)


def _set_at(value: Any, path: str, replacement: Any) -> None:
    parts = path.split(".")
    cursor = value
    for part in parts[:-1]:
        cursor = cursor[int(part)] if isinstance(cursor, list) else cursor[part]
    last = parts[-1]
    if isinstance(cursor, list):
        cursor[int(last)] = replacement
    else:
        cursor[last] = replacement


def _remove_at(value: Any, path: str) -> None:
    parts = path.split(".")
    cursor = value
    for part in parts[:-1]:
        cursor = cursor[int(part)] if isinstance(cursor, list) else cursor[part]
    last = parts[-1]
    if isinstance(cursor, list):
        del cursor[int(last)]
    else:
        del cursor[last]


def verdicts() -> list[dict[str, Any]]:
    """One verdict per golden fixture, schema negative case, and reader case."""
    validator = _schema_validator()
    results: list[dict[str, Any]] = []
    for name in sorted(
        path.name for path in (FIXTURE_ROOT / "positive").glob("semantic-ir*.json")
    ):
        document = json.loads((FIXTURE_ROOT / "positive" / name).read_text())
        results.append(
            {
                "id": f"positive/{name}",
                "schemaValid": schema_valid(validator, document),
                "diagnostics": sorted(d["code"] for d in read_semantic_ir(document)),
                "normalized": normalize(document),
            }
        )
    for case in json.loads((FIXTURE_ROOT / "negative" / "cases.json").read_text()):
        if case.get("schema") != "semantic-ir.schema.json":
            continue
        document = json.loads((FIXTURE_ROOT / case["base"]).read_text())
        if "set" in case:
            _set_at(document, case["set"]["path"], case["set"]["value"])
        if "remove" in case:
            _remove_at(document, case["remove"])
        results.append(
            {
                "id": f"negative/{case['id']}",
                "schemaValid": schema_valid(validator, document),
            }
        )
    for case in json.loads(
        (FIXTURE_ROOT / "negative" / "reader-cases.json").read_text()
    ):
        document = json.loads((FIXTURE_ROOT / case["base"]).read_text())
        _set_at(document, case["set"]["path"], case["set"]["value"])
        if "also" in case:
            _set_at(document, case["also"]["path"], case["also"]["value"])
        hits = [d for d in read_semantic_ir(document) if d["code"] == case["code"]]
        results.append(
            {
                "id": f"reader/{case['id']}",
                "code": case["code"],
                "hit": bool(hits),
                "path": hits[0]["path"] if hits else None,
            }
        )
    return results


def _cli_read(argv: list[str]) -> int:
    """``--read <file> [--export <identity> ...]``: print diagnostics as JSON."""
    path = argv[argv.index("--read") + 1]
    exports = {argv[i + 1] for i, arg in enumerate(argv) if arg == "--export"}
    document = json.loads(Path(path).read_text())
    validator = _schema_validator()
    result = {
        "schemaValid": schema_valid(validator, document),
        "diagnostics": read_semantic_ir(document, exports),
    }
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    if "--read" in sys.argv:
        sys.exit(_cli_read(sys.argv))
    if "--verdicts" in sys.argv:
        print(json.dumps(verdicts(), indent=None, sort_keys=True))
    else:
        print(__doc__)
