"""The ``python-backend`` conformance adapter (issue #23, FR-132).

The harness starts this file as a process with its working directory at
``conformance/`` and reads one JSON array from standard output carrying one
``conformance/schema/adapter-result.schema.json`` document per corpus case.

It imports nothing under ``conformance/oracle/``. It cannot: it is Python, and
the import surface is an ES module. That is the point rather than an obstacle —
the corpus is an independent yardstick only for as long as the thing it measures
was written independently of it, and a language boundary makes accidental
transcription impossible in a way a lint rule does not.

Cases arrive already materialized, from ``tools/materialize-cases.mjs``. Base
loading and JSON Patch application are mechanical, carry no judgement, and a bug
in either reports as a conformance divergence indistinguishable from a reader
bug. Reading a bundle somebody else assembled keeps this adapter's divergences
attributable to its reader.

Every judgement is this repository's own Python reader,
``tests/semantic_ir_reader.py``: the cross-field diagnostics, the schema layer,
and the normalized bytes.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPOSITORY_ROOT = HERE.parents[2]
sys.path.insert(0, str(REPOSITORY_ROOT / "tests"))

import semantic_ir_reader as reader  # noqa: E402

ADAPTER_ID = "python-backend"
ADAPTER_BASE_VERSION = "0.1.0"

#: The owner recorded on a diagnostic no declaration owns.
ORACLE_OWNER = "ix://agent-ix/filament-core-data/semantic-ir"


def pointer(prefix: str, dotted: str) -> str:
    """Renders the reader's dotted path as the RFC 6901 pointer the corpus uses."""
    out = prefix
    if dotted:
        for segment in dotted.split("."):
            out += "/" + segment.replace("~", "~0").replace("/", "~1")
    return out


def _node_at(bundle: Any, pointer_text: str) -> list[Any]:
    """The chain of nodes from the bundle root to the addressed node."""
    chain: list[Any] = [bundle]
    node = bundle
    if pointer_text:
        for raw in pointer_text[1:].split("/"):
            token = raw.replace("~1", "/").replace("~0", "~")
            if isinstance(node, list):
                index = int(token) if token.isdigit() else -1
                node = node[index] if 0 <= index < len(node) else None
            elif isinstance(node, dict):
                node = node.get(token)
            else:
                node = None
            chain.append(node)
    return chain


def _usable_locus(value: Any) -> bool:
    """Whether a locus satisfies the whole published ``sourceLocus`` schema.

    A locus the published schema would reject is not a location — it is the
    defect. Carrying it beside a diagnostic would send a reader to line 0 of a
    file, and the one case where that happens is a case about exactly this.
    """
    from jsonschema import Draft202012Validator

    key = PUBLISHED_BASE + "common.schema.json#/$defs/sourceLocus"
    if key not in _validators:
        _validators[key] = Draft202012Validator(
            {"$ref": key}, registry=_schema_registry()
        )
    return _validators[key].is_valid(value)


def _locus_of(chain: list[Any]) -> Any:
    """The first valid candidate of a node chain, deepest node first.

    The candidates are the addressed node's ``origin.source``, the nearest
    ancestor's valid one, and the ``sourceSpan`` of the nearest enclosing
    clause: an object carrying a string ``language`` and a string ``text``.
    """
    for node in reversed(chain):
        origin = node.get("origin") if isinstance(node, dict) else None
        if isinstance(origin, dict) and _usable_locus(origin.get("source")):
            return origin["source"]
    for node in reversed(chain):
        if (
            isinstance(node, dict)
            and isinstance(node.get("language"), str)
            and isinstance(node.get("text"), str)
        ):
            return node["sourceSpan"] if _usable_locus(node.get("sourceSpan")) else None
    return None


def render(bundle: Any, rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Renders reader rows as diagnostics with the locus and owner beside them.

    ``locus`` is the first valid candidate of ``_locus_of``; ``owner`` is the
    nearest owning declaration's identity. Both are resolved by walking back up
    the pointer rather than by being carried along with the row, so a rule
    states where the problem is and nothing more.
    """
    out = []
    for row in rows:
        chain = _node_at(bundle, row["pointer"])
        locus = json.loads(json.dumps(_locus_of(chain)))
        owner = None
        for node in reversed(chain):
            if (
                isinstance(node, dict)
                and isinstance(node.get("identity"), str)
                and node["identity"].startswith("ix://")
            ):
                owner = node["identity"]
                break
        diagnostic: dict[str, Any] = {
            "code": row["code"],
            "severity": "error",
            "message": row["message"],
            "owner": owner or ORACLE_OWNER,
            "blocking": True,
            "causes": [],
            "related": [],
        }
        if locus is not None:
            diagnostic["locus"] = locus
        out.append({"pointer": row["pointer"], "diagnostic": diagnostic})
    return out


def sort_key(entry: dict[str, Any]) -> tuple[str, str]:
    """Diagnostic order: by pointer, then by code, both by code point."""
    return (entry["pointer"], entry["diagnostic"]["code"])


# ------------------------------------------------------------ schema layer ---

PUBLISHED_SCHEMAS = REPOSITORY_ROOT / "schema" / "semantic" / "v1"
CONFORMANCE_SCHEMAS = REPOSITORY_ROOT / "conformance" / "schema"
PUBLISHED_BASE = "https://schemas.agent-ix.org/filament-core-data/v1/"
CONFORMANCE_BASE = "https://schemas.agent-ix.org/filament-core-data/conformance/v1/"

#: The contract states `format: date-time` as the RFC 3339 section 5.6 grammar.
#: Each such assertion is replaced by this pattern, which
#: conformance/tools/date-time-pattern.mjs generates and checks.
DATE_TIME_PATTERN = (
    r"\A(?:[0-9]{4}-(?:0[13578]|1[02])-(?:0[1-9]|[12][0-9]|3[01])|[0-9]{4}-(?:"
    r"0[469]|11)-(?:0[1-9]|[12][0-9]|30)|[0-9]{4}-02-(?:0[1-9]|1[0-9]|2[0-8])|"
    r"(?:[0-9]{2}(?:0[48]|[2468][048]|[13579][26])|(?:0[048]|[2468][048]|[1357"
    r"9][26])00)-02-29)[Tt](?:(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9](?:\.["
    r"0-9]+)?(?:[Zz]|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])|(?:23:59:60(?:\.[0-9"
    r"]+)?[Zz]|23:59:60(?:\.[0-9]+)?\+00:00|00:59:60(?:\.[0-9]+)?\+01:00|01:59"
    r":60(?:\.[0-9]+)?\+02:00|02:59:60(?:\.[0-9]+)?\+03:00|03:59:60(?:\.[0-9]+"
    r")?\+04:00|04:59:60(?:\.[0-9]+)?\+05:00|05:59:60(?:\.[0-9]+)?\+06:00|06:5"
    r"9:60(?:\.[0-9]+)?\+07:00|07:59:60(?:\.[0-9]+)?\+08:00|08:59:60(?:\.[0-9]"
    r"+)?\+09:00|09:59:60(?:\.[0-9]+)?\+10:00|10:59:60(?:\.[0-9]+)?\+11:00|11:"
    r"59:60(?:\.[0-9]+)?\+12:00|12:59:60(?:\.[0-9]+)?\+13:00|13:59:60(?:\.[0-9"
    r"]+)?\+14:00|14:59:60(?:\.[0-9]+)?\+15:00|15:59:60(?:\.[0-9]+)?\+16:00|16"
    r":59:60(?:\.[0-9]+)?\+17:00|17:59:60(?:\.[0-9]+)?\+18:00|18:59:60(?:\.[0-"
    r"9]+)?\+19:00|19:59:60(?:\.[0-9]+)?\+20:00|20:59:60(?:\.[0-9]+)?\+21:00|2"
    r"1:59:60(?:\.[0-9]+)?\+22:00|22:59:60(?:\.[0-9]+)?\+23:00|(?=(?:00:[0-5]["
    r"0-9]:60(?:\.[0-9]+)?\+00:|01:[0-5][0-9]:60(?:\.[0-9]+)?\+01:|02:[0-5][0-"
    r"9]:60(?:\.[0-9]+)?\+02:|03:[0-5][0-9]:60(?:\.[0-9]+)?\+03:|04:[0-5][0-9]"
    r":60(?:\.[0-9]+)?\+04:|05:[0-5][0-9]:60(?:\.[0-9]+)?\+05:|06:[0-5][0-9]:6"
    r"0(?:\.[0-9]+)?\+06:|07:[0-5][0-9]:60(?:\.[0-9]+)?\+07:|08:[0-5][0-9]:60("
    r"?:\.[0-9]+)?\+08:|09:[0-5][0-9]:60(?:\.[0-9]+)?\+09:|10:[0-5][0-9]:60(?:"
    r"\.[0-9]+)?\+10:|11:[0-5][0-9]:60(?:\.[0-9]+)?\+11:|12:[0-5][0-9]:60(?:\."
    r"[0-9]+)?\+12:|13:[0-5][0-9]:60(?:\.[0-9]+)?\+13:|14:[0-5][0-9]:60(?:\.[0"
    r"-9]+)?\+14:|15:[0-5][0-9]:60(?:\.[0-9]+)?\+15:|16:[0-5][0-9]:60(?:\.[0-9"
    r"]+)?\+16:|17:[0-5][0-9]:60(?:\.[0-9]+)?\+17:|18:[0-5][0-9]:60(?:\.[0-9]+"
    r")?\+18:|19:[0-5][0-9]:60(?:\.[0-9]+)?\+19:|20:[0-5][0-9]:60(?:\.[0-9]+)?"
    r"\+20:|21:[0-5][0-9]:60(?:\.[0-9]+)?\+21:|22:[0-5][0-9]:60(?:\.[0-9]+)?\+"
    r"22:|23:[0-5][0-9]:60(?:\.[0-9]+)?\+23:))(?=(?:[0-9]{2}:00:60(?:\.[0-9]+)"
    r"?\+[0-9]{2}:01|[0-9]{2}:01:60(?:\.[0-9]+)?\+[0-9]{2}:02|[0-9]{2}:02:60(?"
    r":\.[0-9]+)?\+[0-9]{2}:03|[0-9]{2}:03:60(?:\.[0-9]+)?\+[0-9]{2}:04|[0-9]{"
    r"2}:04:60(?:\.[0-9]+)?\+[0-9]{2}:05|[0-9]{2}:05:60(?:\.[0-9]+)?\+[0-9]{2}"
    r":06|[0-9]{2}:06:60(?:\.[0-9]+)?\+[0-9]{2}:07|[0-9]{2}:07:60(?:\.[0-9]+)?"
    r"\+[0-9]{2}:08|[0-9]{2}:08:60(?:\.[0-9]+)?\+[0-9]{2}:09|[0-9]{2}:09:60(?:"
    r"\.[0-9]+)?\+[0-9]{2}:10|[0-9]{2}:10:60(?:\.[0-9]+)?\+[0-9]{2}:11|[0-9]{2"
    r"}:11:60(?:\.[0-9]+)?\+[0-9]{2}:12|[0-9]{2}:12:60(?:\.[0-9]+)?\+[0-9]{2}:"
    r"13|[0-9]{2}:13:60(?:\.[0-9]+)?\+[0-9]{2}:14|[0-9]{2}:14:60(?:\.[0-9]+)?\+"
    r"[0-9]{2}:15|[0-9]{2}:15:60(?:\.[0-9]+)?\+[0-9]{2}:16|[0-9]{2}:16:60(?:\."
    r"[0-9]+)?\+[0-9]{2}:17|[0-9]{2}:17:60(?:\.[0-9]+)?\+[0-9]{2}:18|[0-9]{2}:"
    r"18:60(?:\.[0-9]+)?\+[0-9]{2}:19|[0-9]{2}:19:60(?:\.[0-9]+)?\+[0-9]{2}:20"
    r"|[0-9]{2}:20:60(?:\.[0-9]+)?\+[0-9]{2}:21|[0-9]{2}:21:60(?:\.[0-9]+)?\+["
    r"0-9]{2}:22|[0-9]{2}:22:60(?:\.[0-9]+)?\+[0-9]{2}:23|[0-9]{2}:23:60(?:\.["
    r"0-9]+)?\+[0-9]{2}:24|[0-9]{2}:24:60(?:\.[0-9]+)?\+[0-9]{2}:25|[0-9]{2}:2"
    r"5:60(?:\.[0-9]+)?\+[0-9]{2}:26|[0-9]{2}:26:60(?:\.[0-9]+)?\+[0-9]{2}:27|"
    r"[0-9]{2}:27:60(?:\.[0-9]+)?\+[0-9]{2}:28|[0-9]{2}:28:60(?:\.[0-9]+)?\+[0"
    r"-9]{2}:29|[0-9]{2}:29:60(?:\.[0-9]+)?\+[0-9]{2}:30|[0-9]{2}:30:60(?:\.[0"
    r"-9]+)?\+[0-9]{2}:31|[0-9]{2}:31:60(?:\.[0-9]+)?\+[0-9]{2}:32|[0-9]{2}:32"
    r":60(?:\.[0-9]+)?\+[0-9]{2}:33|[0-9]{2}:33:60(?:\.[0-9]+)?\+[0-9]{2}:34|["
    r"0-9]{2}:34:60(?:\.[0-9]+)?\+[0-9]{2}:35|[0-9]{2}:35:60(?:\.[0-9]+)?\+[0-"
    r"9]{2}:36|[0-9]{2}:36:60(?:\.[0-9]+)?\+[0-9]{2}:37|[0-9]{2}:37:60(?:\.[0-"
    r"9]+)?\+[0-9]{2}:38|[0-9]{2}:38:60(?:\.[0-9]+)?\+[0-9]{2}:39|[0-9]{2}:39:"
    r"60(?:\.[0-9]+)?\+[0-9]{2}:40|[0-9]{2}:40:60(?:\.[0-9]+)?\+[0-9]{2}:41|[0"
    r"-9]{2}:41:60(?:\.[0-9]+)?\+[0-9]{2}:42|[0-9]{2}:42:60(?:\.[0-9]+)?\+[0-9"
    r"]{2}:43|[0-9]{2}:43:60(?:\.[0-9]+)?\+[0-9]{2}:44|[0-9]{2}:44:60(?:\.[0-9"
    r"]+)?\+[0-9]{2}:45|[0-9]{2}:45:60(?:\.[0-9]+)?\+[0-9]{2}:46|[0-9]{2}:46:6"
    r"0(?:\.[0-9]+)?\+[0-9]{2}:47|[0-9]{2}:47:60(?:\.[0-9]+)?\+[0-9]{2}:48|[0-"
    r"9]{2}:48:60(?:\.[0-9]+)?\+[0-9]{2}:49|[0-9]{2}:49:60(?:\.[0-9]+)?\+[0-9]"
    r"{2}:50|[0-9]{2}:50:60(?:\.[0-9]+)?\+[0-9]{2}:51|[0-9]{2}:51:60(?:\.[0-9]"
    r"+)?\+[0-9]{2}:52|[0-9]{2}:52:60(?:\.[0-9]+)?\+[0-9]{2}:53|[0-9]{2}:53:60"
    r"(?:\.[0-9]+)?\+[0-9]{2}:54|[0-9]{2}:54:60(?:\.[0-9]+)?\+[0-9]{2}:55|[0-9"
    r"]{2}:55:60(?:\.[0-9]+)?\+[0-9]{2}:56|[0-9]{2}:56:60(?:\.[0-9]+)?\+[0-9]{"
    r"2}:57|[0-9]{2}:57:60(?:\.[0-9]+)?\+[0-9]{2}:58|[0-9]{2}:58:60(?:\.[0-9]+"
    r")?\+[0-9]{2}:59))(?:[01][0-9]|2[0-3]):[0-5][0-9]:60(?:\.[0-9]+)?\+(?:[01"
    r"][0-9]|2[0-3]):[0-5][0-9]|(?=(?:00:[0-5][0-9]:60(?:\.[0-9]+)?-23:|01:[0-"
    r"5][0-9]:60(?:\.[0-9]+)?-22:|02:[0-5][0-9]:60(?:\.[0-9]+)?-21:|03:[0-5][0"
    r"-9]:60(?:\.[0-9]+)?-20:|04:[0-5][0-9]:60(?:\.[0-9]+)?-19:|05:[0-5][0-9]:"
    r"60(?:\.[0-9]+)?-18:|06:[0-5][0-9]:60(?:\.[0-9]+)?-17:|07:[0-5][0-9]:60(?"
    r":\.[0-9]+)?-16:|08:[0-5][0-9]:60(?:\.[0-9]+)?-15:|09:[0-5][0-9]:60(?:\.["
    r"0-9]+)?-14:|10:[0-5][0-9]:60(?:\.[0-9]+)?-13:|11:[0-5][0-9]:60(?:\.[0-9]"
    r"+)?-12:|12:[0-5][0-9]:60(?:\.[0-9]+)?-11:|13:[0-5][0-9]:60(?:\.[0-9]+)?-"
    r"10:|14:[0-5][0-9]:60(?:\.[0-9]+)?-09:|15:[0-5][0-9]:60(?:\.[0-9]+)?-08:|"
    r"16:[0-5][0-9]:60(?:\.[0-9]+)?-07:|17:[0-5][0-9]:60(?:\.[0-9]+)?-06:|18:["
    r"0-5][0-9]:60(?:\.[0-9]+)?-05:|19:[0-5][0-9]:60(?:\.[0-9]+)?-04:|20:[0-5]"
    r"[0-9]:60(?:\.[0-9]+)?-03:|21:[0-5][0-9]:60(?:\.[0-9]+)?-02:|22:[0-5][0-9"
    r"]:60(?:\.[0-9]+)?-01:|23:[0-5][0-9]:60(?:\.[0-9]+)?-00:))(?=(?:[0-9]{2}:"
    r"00:60(?:\.[0-9]+)?-[0-9]{2}:59|[0-9]{2}:01:60(?:\.[0-9]+)?-[0-9]{2}:58|["
    r"0-9]{2}:02:60(?:\.[0-9]+)?-[0-9]{2}:57|[0-9]{2}:03:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:56|[0-9]{2}:04:60(?:\.[0-9]+)?-[0-9]{2}:55|[0-9]{2}:05:60(?:\.[0-9]+"
    r")?-[0-9]{2}:54|[0-9]{2}:06:60(?:\.[0-9]+)?-[0-9]{2}:53|[0-9]{2}:07:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:52|[0-9]{2}:08:60(?:\.[0-9]+)?-[0-9]{2}:51|[0-9]{2}:"
    r"09:60(?:\.[0-9]+)?-[0-9]{2}:50|[0-9]{2}:10:60(?:\.[0-9]+)?-[0-9]{2}:49|["
    r"0-9]{2}:11:60(?:\.[0-9]+)?-[0-9]{2}:48|[0-9]{2}:12:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:47|[0-9]{2}:13:60(?:\.[0-9]+)?-[0-9]{2}:46|[0-9]{2}:14:60(?:\.[0-9]+"
    r")?-[0-9]{2}:45|[0-9]{2}:15:60(?:\.[0-9]+)?-[0-9]{2}:44|[0-9]{2}:16:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:43|[0-9]{2}:17:60(?:\.[0-9]+)?-[0-9]{2}:42|[0-9]{2}:"
    r"18:60(?:\.[0-9]+)?-[0-9]{2}:41|[0-9]{2}:19:60(?:\.[0-9]+)?-[0-9]{2}:40|["
    r"0-9]{2}:20:60(?:\.[0-9]+)?-[0-9]{2}:39|[0-9]{2}:21:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:38|[0-9]{2}:22:60(?:\.[0-9]+)?-[0-9]{2}:37|[0-9]{2}:23:60(?:\.[0-9]+"
    r")?-[0-9]{2}:36|[0-9]{2}:24:60(?:\.[0-9]+)?-[0-9]{2}:35|[0-9]{2}:25:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:34|[0-9]{2}:26:60(?:\.[0-9]+)?-[0-9]{2}:33|[0-9]{2}:"
    r"27:60(?:\.[0-9]+)?-[0-9]{2}:32|[0-9]{2}:28:60(?:\.[0-9]+)?-[0-9]{2}:31|["
    r"0-9]{2}:29:60(?:\.[0-9]+)?-[0-9]{2}:30|[0-9]{2}:30:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:29|[0-9]{2}:31:60(?:\.[0-9]+)?-[0-9]{2}:28|[0-9]{2}:32:60(?:\.[0-9]+"
    r")?-[0-9]{2}:27|[0-9]{2}:33:60(?:\.[0-9]+)?-[0-9]{2}:26|[0-9]{2}:34:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:25|[0-9]{2}:35:60(?:\.[0-9]+)?-[0-9]{2}:24|[0-9]{2}:"
    r"36:60(?:\.[0-9]+)?-[0-9]{2}:23|[0-9]{2}:37:60(?:\.[0-9]+)?-[0-9]{2}:22|["
    r"0-9]{2}:38:60(?:\.[0-9]+)?-[0-9]{2}:21|[0-9]{2}:39:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:20|[0-9]{2}:40:60(?:\.[0-9]+)?-[0-9]{2}:19|[0-9]{2}:41:60(?:\.[0-9]+"
    r")?-[0-9]{2}:18|[0-9]{2}:42:60(?:\.[0-9]+)?-[0-9]{2}:17|[0-9]{2}:43:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:16|[0-9]{2}:44:60(?:\.[0-9]+)?-[0-9]{2}:15|[0-9]{2}:"
    r"45:60(?:\.[0-9]+)?-[0-9]{2}:14|[0-9]{2}:46:60(?:\.[0-9]+)?-[0-9]{2}:13|["
    r"0-9]{2}:47:60(?:\.[0-9]+)?-[0-9]{2}:12|[0-9]{2}:48:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:11|[0-9]{2}:49:60(?:\.[0-9]+)?-[0-9]{2}:10|[0-9]{2}:50:60(?:\.[0-9]+"
    r")?-[0-9]{2}:09|[0-9]{2}:51:60(?:\.[0-9]+)?-[0-9]{2}:08|[0-9]{2}:52:60(?:"
    r"\.[0-9]+)?-[0-9]{2}:07|[0-9]{2}:53:60(?:\.[0-9]+)?-[0-9]{2}:06|[0-9]{2}:"
    r"54:60(?:\.[0-9]+)?-[0-9]{2}:05|[0-9]{2}:55:60(?:\.[0-9]+)?-[0-9]{2}:04|["
    r"0-9]{2}:56:60(?:\.[0-9]+)?-[0-9]{2}:03|[0-9]{2}:57:60(?:\.[0-9]+)?-[0-9]"
    r"{2}:02|[0-9]{2}:58:60(?:\.[0-9]+)?-[0-9]{2}:01|[0-9]{2}:59:60(?:\.[0-9]+"
    r")?-[0-9]{2}:00))(?:[01][0-9]|2[0-3]):[0-5][0-9]:60(?:\.[0-9]+)?-(?:[01]["
    r"0-9]|2[0-3]):[0-5][0-9]))\Z"
)

_registry = None


def _schema_registry() -> Any:
    """Every published and conformance schema, resolvable by its own ``$id``."""
    global _registry
    if _registry is None:
        import re

        from referencing import Registry, Resource

        resources = []
        for root in (PUBLISHED_SCHEMAS, CONFORMANCE_SCHEMAS):
            for path in sorted(root.glob("*.schema.json")):
                schema = json.loads(path.read_text())
                # jsonschema reports a failing `false` subschema without the
                # member's path, so a forbidden member is stated as a schema
                # that no instance satisfies, which keeps the path.
                pending = [schema]
                while pending:
                    node = pending.pop()
                    if isinstance(node, dict):
                        # ECMA-262 `$` matches only at the end of the input;
                        # Python's also matches before a final line feed. The
                        # pattern is split into escapes, classes and single
                        # characters, and a lone `$` token is written as `\Z`.
                        if isinstance(node.get("pattern"), str):
                            node["pattern"] = "".join(
                                r"\Z" if token == "$" else token
                                for token in re.findall(
                                    r"\\.|\[(?:\\.|[^\]\\])*\]|[^\\\[]|.",
                                    node["pattern"],
                                    re.S,
                                )
                            )
                        if node.get("format") == "date-time":
                            del node["format"]
                            node["allOf"] = [
                                *node.get("allOf", []),
                                {"pattern": DATE_TIME_PATTERN},
                            ]
                        members = node.get("properties")
                        if isinstance(members, dict):
                            for name, member in members.items():
                                if member is False:
                                    members[name] = {"not": {}}
                        pending.extend(node.values())
                    elif isinstance(node, list):
                        pending.extend(node)
                resources.append((schema["$id"], Resource.from_contents(schema)))
        _registry = Registry().with_resources(resources)
    return _registry


_validators: dict[str, Any] = {}


def _validator(schema_id: str) -> Any:
    from jsonschema import Draft202012Validator

    if schema_id not in _validators:
        registry = _schema_registry()
        schema = registry.get_or_retrieve(schema_id).value.contents
        _validators[schema_id] = Draft202012Validator(
            schema,
            registry=registry,
            format_checker=Draft202012Validator.FORMAT_CHECKER,
        )
    return _validators[schema_id]


def _instance_pointer(error: Any) -> str:
    out = ""
    for token in error.absolute_path:
        text = str(token).replace("~", "~0").replace("/", "~1")
        out += "/" + text
    return out


def _flatten(errors: list[Any]) -> list[Any]:
    """The failures that sit at the schema-violation sites, one per failing node.

    A failing ``anyOf`` or ``oneOf`` that no branch decides is itself the
    failure. When exactly one branch has none of its discriminators failing,
    that branch's failures stand for it. A discriminator is a failing
    ``type``, ``const``, ``enum`` or ``required`` on the value, a failing
    ``const`` or ``enum`` on a member the value carries, or a nested combinator
    whose every branch has a failing discriminator, each reached through
    ``$ref`` and ``allOf`` only (``if`` and ``then`` are not).
    """
    out: list[Any] = []
    for error in errors:
        context = list(error.context or ())
        branch_count = (
            len(error.validator_value) if error.validator in {"anyOf", "oneOf"} else 0
        )
        if not branch_count or not context:
            out.append(error)
            continue
        groups: list[list[Any]] = [[] for _ in range(branch_count)]
        for inner in context:
            groups[inner.relative_schema_path[0]].append(inner)
        if error.validator == "oneOf" and any(not group for group in groups):
            out.append(error)
            continue
        # Every error in the combinator's tree, parents before their branches.
        tree: list[Any] = []
        pending = list(context)
        while pending:
            inner = pending.pop()
            tree.append(inner)
            pending.extend(inner.context or ())
        decides: dict[int, bool] = {}
        for inner in reversed(tree):
            steps = list(inner.relative_schema_path)[1:]
            through = all(
                step == "allOf" or isinstance(step, int) for step in steps[:-1]
            )
            if inner.validator in {"anyOf", "oneOf"}:
                nested = [[] for _ in inner.validator_value]
                for leaf in inner.context or ():
                    nested[leaf.relative_schema_path[0]].append(leaf)
                decides[id(inner)] = through and all(
                    any(decides[id(leaf)] for leaf in group) for group in nested
                )
            elif not inner.relative_path:
                decides[id(inner)] = through and inner.validator in {
                    "type",
                    "const",
                    "enum",
                    "required",
                }
            else:
                position = steps.index("properties") if "properties" in steps else -1
                decides[id(inner)] = (
                    len(inner.relative_path) == 1
                    and inner.validator in {"const", "enum"}
                    and position >= 0
                    and "then" not in steps
                    and "else" not in steps
                    and all(
                        step == "allOf" or isinstance(step, int)
                        for step in steps[:position] + steps[position + 2 : -1]
                    )
                )
        selected = [
            group for group in groups if not any(decides[id(inner)] for inner in group)
        ]
        out.extend(_flatten(selected[0]) if len(selected) == 1 else [error])
    return out


def _collapse(errors: list[Any], prefix: str) -> list[dict[str, str]]:
    """One row per distinct failing location, in pointer order."""
    by_path: dict[str, str] = {}
    for error in errors:
        path = prefix + _instance_pointer(error)
        text = f"{error.validator}: {error.message}"
        if path not in by_path or text < by_path[path]:
            by_path[path] = text
    return [{"pointer": path, "message": by_path[path]} for path in sorted(by_path)]


def _graph_order_rows(graph: dict[str, Any]) -> list[dict[str, str]]:
    """Cross-entry constraints that the closed JSON Schema cannot express."""
    packages = graph["packages"]
    rows: list[dict[str, str]] = []
    if sum(package["identity"] == graph["rootPackage"] for package in packages) != 1:
        rows.append(
            {
                "pointer": "/packageGraph/rootPackage",
                "message": "root package must appear exactly once",
            }
        )
    for index in range(1, len(packages)):
        if packages[index - 1]["identity"] >= packages[index]["identity"]:
            rows.append(
                {
                    "pointer": f"/packageGraph/packages/{index}/identity",
                    "message": "package identities must increase",
                }
            )
    for index, package in enumerate(packages):
        for name in ("imports", "exports"):
            values = package[name]
            for position in range(1, len(values)):
                if values[position - 1] >= values[position]:
                    at = f"/packageGraph/packages/{index}/{name}/{position}"
                    rows.append(
                        {
                            "pointer": at,
                            "message": f"{name} must increase by identity",
                        }
                    )
    return rows


def schema_diagnostics(bundle: Any) -> list[dict[str, str]]:
    """The schema layer's rows over one input bundle, collapsed and ordered.

    The bundle schema is evaluated once. Only when it reports nothing are the
    rules the published schemas cannot express consulted: a document the
    schemas reject is not a document whose cross-field meaning is worth an
    opinion.
    """
    if not isinstance(bundle, dict):
        return [{"pointer": "", "message": "type: must be object"}]
    rows = _collapse(
        _flatten(
            list(
                _validator(CONFORMANCE_BASE + "input-bundle.schema.json").iter_errors(
                    bundle
                )
            )
        ),
        "",
    )
    if not rows:
        graph = bundle.get("packageGraph")
        if isinstance(graph, dict):
            rows.extend(_graph_order_rows(graph))
        if "counters" not in _validators:
            # The published schemas with an upper limit of 2**53 - 1 added at
            # every counter: a counter above it then fails at that counter
            # alone, because the unpatched schemas already hold.
            import copy

            from jsonschema import Draft202012Validator
            from referencing import Registry, Resource

            registry = _schema_registry()
            resources = []
            for uri in registry:
                document = copy.deepcopy(registry.get_or_retrieve(uri).value.contents)
                definitions = document.get("$defs", {})
                for name, members in (
                    ("multiplicity", ("lower", "upper")),
                    ("mapBound", ("lower", "upper")),
                    ("sourceLocus", ("startLine", "startColumn", "endLine", "endColumn")),
                ):
                    for member in members if name in definitions else ():
                        definitions[name]["properties"][member]["maximum"] = 2**53 - 1
                for branch in definitions.get("constraint", {}).get("oneOf", []):
                    if "minLength" in branch["properties"]["keyword"].get("enum", []):
                        branch["properties"]["operands"]["properties"]["value"][
                            "maximum"
                        ] = 2**53 - 1
                resources.append((uri, Resource.from_contents(document)))
            patched = Registry().with_resources(resources)
            _validators["counters"] = Draft202012Validator(
                patched.get_or_retrieve(
                    CONFORMANCE_BASE + "input-bundle.schema.json"
                ).value.contents,
                registry=patched,
                format_checker=Draft202012Validator.FORMAT_CHECKER,
            )
        rows.extend(
            _collapse(_flatten(list(_validators["counters"].iter_errors(bundle))), "")
        )
        ir = bundle.get("ir")
        if isinstance(ir, dict):
            rows.extend(
                {"pointer": pointer("/ir", row["path"]), "message": row["message"]}
                for row in reader.construct_diagnostics(ir)
            )
    paths = [row["pointer"] for row in rows]
    return sorted(
        (
            row
            for row in rows
            if not any(
                other != row["pointer"] and other.startswith(row["pointer"] + "/")
                for other in paths
            )
        ),
        key=lambda row: row["pointer"],
    )


# ------------------------------------------------- supplementary rules ------

#: The finite expansion bound the corpus manifest declares.
DEPTH_LIMIT = 256

#: The role a type carries when the package is obliged to account for it.
ENTITY_ROLE = "agent-ix:entity"


def _types_by_identity(ir: Any) -> dict[str, dict[str, Any]]:
    out: dict[str, dict[str, Any]] = {}
    for definition in reader._objects(
        ir.get("types") if isinstance(ir, dict) else None
    ):
        identity = definition.get("identity")
        if isinstance(identity, str) and identity not in out:
            out[identity] = definition
    return out


def _row(code: str, pointer_text: str, message: str) -> dict[str, str]:
    return {
        "code": f"agent-ix.semantic-ir.{code}",
        "pointer": pointer_text,
        "message": message,
    }


def _identity_nodes(node: Any, at: str, out: list[tuple[str, str]]) -> None:
    """Every declared identity in document order, with the pointer that carries it.

    A semantic identity is unique across the whole document rather than within
    the member that declares it, so this walks every node instead of each
    collection separately: a field that reuses a type's identity is the same
    defect as a type that reuses one.
    """
    if isinstance(node, dict):
        identity = node.get("identity")
        if isinstance(identity, str):
            out.append((identity, f"{at}/identity"))
        for key in sorted(node):
            # Construct declarations carry the identity axis (for example
            # `none`), rather than declaring a semantic node identity.
            if key != "identity" and not (at == "/ir" and key == "constructs"):
                _identity_nodes(node[key], f"{at}/{key}", out)
    elif isinstance(node, list):
        for index, item in enumerate(node):
            _identity_nodes(item, f"{at}/{index}", out)


def _alias_chain(
    types: dict[str, dict[str, Any]], start: str
) -> tuple[str, int, str | None]:
    """Walks an alias chain, returning ``(outcome, hops, terminal)``.

    ``outcome`` is ``cycle`` where the chain closes on itself, ``unresolved``
    where a link names no declared type, ``deep`` where it is longer than the
    declared bound, and ``resolved`` otherwise. An alias that resolves to
    nothing and an alias that resolves to itself are different defects and the
    contract names them separately, so they are not collapsed here.
    """
    seen = {start}
    current = start
    hops = 0
    while True:
        # The native clock is a place, not a node: a chain that reaches it ends there.
        if (
            reader._native_scalar(current) is not None
            or current == "ix://filament/native/Clock"
        ):
            return ("deep" if hops > DEPTH_LIMIT else "resolved", hops, current)
        definition = types.get(current)
        if definition is None:
            return ("unresolved", hops, None)
        if definition.get("kind") != "alias":
            return ("deep" if hops > DEPTH_LIMIT else "resolved", hops, current)
        target = definition.get("target")
        if not isinstance(target, str):
            return ("unresolved", hops, None)
        hops += 1
        if target in seen:
            return ("cycle", hops, None)
        seen.add(target)
        current = target


def _back_edges(edges: dict[Any, list[str]]) -> list[Any]:
    """The packages whose own dependency closes a cycle, in declaration order.

    A cycle is one defect however many packages it runs through, and reporting
    it once at the edge that closes it names the dependency a maintainer would
    remove. Reporting it at every package on the ring names the whole ring and
    leaves the reader to work out which link is the mistake.
    """
    state: dict[Any, str] = {}
    closing: list[Any] = []

    def visit(node: Any) -> None:
        state[node] = "open"
        for next_node in edges.get(node, ()):
            if state.get(next_node) == "open":
                if node not in closing:
                    closing.append(node)
            elif next_node not in state and next_node in edges:
                visit(next_node)
        state[node] = "done"

    for node in edges:
        if node not in state:
            visit(node)
    return closing


def supplementary(bundle: Any, ir: Any) -> list[dict[str, str]]:
    """The rules this adapter decides beyond the shared reader's own.

    The shared reader in ``tests/semantic_ir_reader.py`` judges one IR document.
    Half of the contract's cross-field obligations are about the bundle around
    it — the selected graph that exports a type and resolves an import, the
    profile that permits an omission — and a rule about the bundle cannot be
    stated by a function that only sees the document.
    """
    out: list[dict[str, str]] = []
    if not isinstance(ir, dict):
        return out
    types = _types_by_identity(ir)
    definitions = reader._objects(ir.get("types"))

    seen: dict[str, str] = {}
    nodes: list[tuple[str, str]] = []
    _identity_nodes(ir, "/ir", nodes)
    for identity, at in nodes:
        if identity in seen:
            out.append(
                _row(
                    "DUPLICATE_IDENTITY",
                    at,
                    f"identity {identity} is already declared at {seen[identity]}",
                )
            )
        else:
            seen[identity] = at

    for index, definition in enumerate(definitions):
        at = f"/ir/types/{index}"
        kind = definition.get("kind")
        target = definition.get("target")
        if kind == "alias" and isinstance(target, str):
            # The shared reader decides the alias at fault for a cycle or a
            # target that names no declared type; the depth bound is this
            # adapter's.
            outcome, hops, _ = _alias_chain(types, definition.get("identity", ""))
            if outcome == "deep":
                out.append(
                    _row(
                        "DEPTH_LIMIT_EXCEEDED",
                        f"{at}/target",
                        "alias expansion exceeded the declared depth limit"
                        f" of {DEPTH_LIMIT}",
                    )
                )
        elif (
            kind == "reference"
            and isinstance(target, str)
            and target not in types
            and target != "ix://filament/native/Clock"
            and reader._native_scalar(target) is None
            and target not in _graph_exports(bundle)
        ):
            out.append(
                _row(
                    "UNRESOLVED_TYPE_REF",
                    f"{at}/target",
                    f"reference target does not resolve: {target}",
                )
            )
        for member in ("items", "values"):
            element = definition.get(member)
            if (
                isinstance(element, str)
                and element not in types
                and element != "ix://filament/native/Clock"
                and reader._native_scalar(element) is None
            ):
                out.append(
                    _row(
                        "UNRESOLVED_ELEMENT_TYPE",
                        f"{at}/{member}",
                        f"element type does not resolve: {element}",
                    )
                )
        for position, variant in enumerate(reader._objects(definition.get("variants"))):
            payload = variant.get("payloadType")
            if (
                isinstance(payload, str)
                and payload not in types
                and payload != "ix://filament/native/Clock"
                and reader._native_scalar(payload) is None
            ):
                out.append(
                    _row(
                        "UNRESOLVED_VARIANT_PAYLOAD",
                        f"{at}/variants/{position}/payloadType",
                        f"variant payload does not resolve: {payload}",
                    )
                )
        names: dict[str, int] = {}
        for position, field in enumerate(reader._objects(definition.get("fields"))):
            name = field.get("name")
            if isinstance(name, str):
                if name in names:
                    out.append(
                        _row(
                            "DUPLICATE_FIELD_NAME",
                            f"{at}/fields/{position}/name",
                            f"field name {name} is already declared"
                            f" at index {names[name]}",
                        )
                    )
                else:
                    names[name] = position
            # fcd#179: this branch used to raise V1_1_NODE_IN_V1_0 when a
            # 1.1.0-only member reached a 1.0.0 document. Contract 1.0.0 is
            # deleted and 2.0.0 is the only contract this adapter is ever
            # handed, so `version == "1.0.0"` can never be true. Deleted
            # rather than left unreachable.

    for index, occurrence in enumerate(reader._objects(ir.get("occurrences"))):
        definition = occurrence.get("definition")
        if not isinstance(definition, str) or definition not in types:
            out.append(
                _row(
                    "UNRESOLVED_OCCURRENCE_DEFINITION",
                    f"/ir/occurrences/{index}/definition",
                    f"occurrence definition does not resolve: {definition}",
                )
            )

    out.extend(_package_context(bundle, ir, types))
    return out


def _package_context(
    bundle: Any, ir: Any, types: dict[str, dict[str, Any]]
) -> list[dict[str, str]]:
    """The rules about the bundle around the document."""
    out: list[dict[str, str]] = []
    if not isinstance(bundle, dict):
        return out
    manifest = bundle.get("manifest")
    graph = bundle.get("packageGraph")
    profile = bundle.get("profile")
    policy = bundle.get("consumerPolicy")

    for index, extension in enumerate(reader._objects(ir.get("extensions"))):
        if extension.get("required") is not True:
            continue
        if not isinstance(policy, dict) or policy.get("unknownExtensions") != "reject":
            continue
        listed = policy.get("extensions")
        known = isinstance(listed, list) and extension.get("identity") in listed
        if not known:
            out.append(
                _row(
                    "UNKNOWN_REQUIRED_EXTENSION",
                    f"/ir/extensions/{index}/identity",
                    "a required extension the consumer policy does not list",
                )
            )

    resolved = {
        package.get("identity")
        for package in reader._objects(
            graph.get("packages") if isinstance(graph, dict) else None
        )
    }
    if isinstance(manifest, dict) and isinstance(graph, dict):
        for index, imported in enumerate(reader._objects(manifest.get("imports"))):
            if imported.get("packageIdentity") not in resolved:
                out.append(
                    _row(
                        "UNRESOLVED_IMPORT",
                        f"/manifest/imports/{index}/packageIdentity",
                        "the package graph resolves no package"
                        f" {imported.get('packageIdentity')}",
                    )
                )

    if isinstance(graph, dict):
        edges = {
            package.get("identity"): [
                dependency
                for dependency in (package.get("imports") or [])
                if isinstance(dependency, str)
            ]
            for package in reader._objects(graph.get("packages"))
        }
        positions = {
            package.get("identity"): index
            for index, package in enumerate(reader._objects(graph.get("packages")))
        }
        for identity in _back_edges(edges):
            out.append(
                _row(
                    "PACKAGE_CYCLE",
                    f"/packageGraph/packages/{positions[identity]}/imports",
                    f"the selected package graph closes a cycle at {identity}",
                )
            )

    owned = set(types) | {identity for identity, _ in _all_identities(ir)}
    for index, mapping in enumerate(reader._objects(bundle.get("mappings"))):
        for member in ("sourceType", "targetType"):
            named = mapping.get(member)
            if isinstance(named, str) and named not in owned:
                out.append(
                    _row(
                        "UNKNOWN_MAPPING_TARGET",
                        f"/mappings/{index}/{member}",
                        f"no declaration owns {named}",
                    )
                )

    exported = {
        entry.get("typeIdentity")
        for entry in reader._objects(
            manifest.get("exports") if isinstance(manifest, dict) else None
        )
    }
    omissions = profile.get("allowedOmissions") if isinstance(profile, dict) else None
    permitted = set(omissions) if isinstance(omissions, list) else set()
    if isinstance(manifest, dict):
        for index, definition in enumerate(reader._objects(ir.get("types"))):
            roles = definition.get("roles")
            identity = definition.get("identity")
            if not isinstance(roles, list) or ENTITY_ROLE not in roles:
                continue
            if identity in exported or identity in permitted:
                continue
            out.append(
                _row(
                    "UNDECLARED_LOSS",
                    f"/ir/types/{index}/identity",
                    "an entity the manifest does not export and the profile"
                    " does not omit",
                )
            )
    return out


def _all_identities(ir: Any) -> list[tuple[str, str]]:
    nodes: list[tuple[str, str]] = []
    _identity_nodes(ir, "/ir", nodes)
    return nodes


def _reaches(edges: dict[Any, list[str]], start: Any, goal: Any) -> bool:
    """Whether ``goal`` is reachable from ``start`` along one or more edges."""
    stack = list(edges.get(start, ()))
    seen: set[Any] = set()
    while stack:
        node = stack.pop()
        if node == goal:
            return True
        if node in seen:
            continue
        seen.add(node)
        stack.extend(edges.get(node, ()))
    return False


def _deepen(row: dict[str, str]) -> dict[str, str]:
    """Addresses a relationship defect at the member that carries the defect.

    The shared reader addresses a composite cycle at the relationship, because a
    relationship is the unit it iterates. The cycle is closed by the target the
    relationship names, and a diagnostic is more useful pointing at the value a
    reader would have to change than at the object containing it.
    """
    if row["code"].endswith("COMPOSITE_CYCLE") and not row["pointer"].endswith(
        "/targetEnd/type"
    ):
        return {**row, "pointer": row["pointer"] + "/targetEnd/type"}
    return row


# ------------------------------------------------------- compatibility ------

#: Most restrictive first. A change set is classified by its worst member,
#: because a release is as compatible as its least compatible change.
CLASSIFICATION_ORDER = (
    "invalid",
    "breaking",
    "unknown",
    "conditional",
    "additive",
    "patch",
)

#: The type members a rule below classifies. A difference anywhere else is a
#: change no rule classifies, which is `unknown` rather than `patch`: not
#: knowing whether something breaks is a different answer from knowing it does
#: not.
CLASSIFIED_TYPE_MEMBERS = frozenset(
    {
        "identity",
        "displayName",
        "kind",
        "roles",
        "origin",
        "sourceSpan",
        "scalar",
        "target",
        "items",
        "values",
        "unknownPolicy",
        "fields",
        "variants",
        "relationships",
        "operations",
        "constraints",
    }
)


def _worst(found: list[str]) -> str:
    for classification in CLASSIFICATION_ORDER:
        if classification in found:
            return classification
    return "patch"


def _by_identity(items: Any) -> dict[str, dict[str, Any]]:
    return {
        entry["identity"]: entry
        for entry in reader._objects(items)
        if isinstance(entry.get("identity"), str)
    }


def _lower_bound(field: dict[str, Any]) -> int:
    """The field's multiplicity floor, read from `multiplicity.lower` alone.

    `classify` only reaches a field after both bundles have already passed
    schema validation, and contract 2.0.0 requires `multiplicity` on every
    field independently of `presence` (FR-059, FR-069) — so a field arriving
    here without one is this adapter's own invariant broken, not a document
    to judge leniently. It refuses rather than deriving a bound from
    `presence`, which is the same forbidden derivation under a different name.
    """
    multiplicity = field.get("multiplicity")
    if not isinstance(multiplicity, dict):
        raise ValueError(
            f"field {field.get('identity')!r} reached compatibility "
            "classification without a multiplicity object; contract 2.0.0 "
            "requires one and this adapter never derives it from presence"
        )
    lower = multiplicity.get("lower")
    if not isinstance(lower, int):
        raise ValueError(
            f"field {field.get('identity')!r} has a multiplicity without an "
            "integer lower bound; contract 2.0.0 requires one and this "
            "adapter never derives it from presence"
        )
    return lower


def _preserves_unknown(policy: Any) -> bool:
    """Whether a consumer policy would keep a member it does not know.

    A consumer that rejects what it does not recognise rejects a new optional
    field as surely as a new extension, so an optional addition is only additive
    where a policy exists and does not reject the unknown.
    """
    return isinstance(policy, dict) and policy.get("unknownExtensions") != "reject"


def _resolves_alike(
    before_types: dict[str, dict[str, Any]],
    after_types: dict[str, dict[str, Any]],
    before_ref: Any,
    after_ref: Any,
) -> bool:
    """Whether two type references name the same type once aliases are followed.

    Sameness is the type the chain ends at, not the kind it has. Two references
    to different records both resolve to "a record", and calling that change a
    patch would let a reference be repointed at unrelated data without anyone
    being told.
    """
    if not isinstance(before_ref, str) or not isinstance(after_ref, str):
        return False
    _, _, left = _alias_chain(before_types, before_ref)
    _, _, right = _alias_chain(after_types, after_ref)
    return left is not None and left == right


def _classify_fields(
    before: dict[str, Any],
    after: dict[str, Any],
    before_types: dict[str, dict[str, Any]],
    after_types: dict[str, dict[str, Any]],
    policy: Any,
    found: list[str],
) -> None:
    before_fields = _by_identity(before.get("fields"))
    after_fields = _by_identity(after.get("fields"))
    for identity, field in after_fields.items():
        was = before_fields.get(identity)
        if was is None:
            if _lower_bound(field) >= 1:
                found.append("breaking")
            elif _preserves_unknown(policy):
                found.append("additive")
            else:
                found.append("conditional")
            continue
        if _lower_bound(was) == 0 and _lower_bound(field) >= 1:
            found.append("breaking")
        elif _lower_bound(was) >= 1 and _lower_bound(field) == 0:
            found.append("additive")
        if was.get("unit") != field.get("unit"):
            found.append("breaking")
        if was.get("defaultKind") != field.get("defaultKind"):
            found.append("conditional")
        if was.get("nullable") != field.get("nullable"):
            found.append("breaking")
        if was.get("typeRef") != field.get("typeRef"):
            found.append(
                "patch"
                if _resolves_alike(
                    before_types, after_types, was.get("typeRef"), field.get("typeRef")
                )
                else "breaking"
            )
    for identity in before_fields:
        if identity not in after_fields:
            found.append("breaking")


def classify(before_bundle: Any, after_bundle: Any) -> str:
    """Classifies the move from one bundle to another.

    The contract states the rules and this states them in Python: a required
    addition, a removal, an incompatible meaning or type change, a stable
    identity change and an unknown-policy tightening are breaking; an optional
    addition is additive only where a consumer policy preserves what it does not
    know; and a change the rules do not cover is `unknown`, which prevents a
    compatible promotion rather than being waved through as a patch.
    """
    before = before_bundle.get("ir") if isinstance(before_bundle, dict) else None
    after = after_bundle.get("ir") if isinstance(after_bundle, dict) else None
    if not isinstance(before, dict) or not isinstance(after, dict):
        return "invalid"
    policy = (
        after_bundle.get("consumerPolicy") if isinstance(after_bundle, dict) else None
    )
    found: list[str] = []

    if before.get("contractVersion") != after.get("contractVersion"):
        found.append("conditional")

    before_extensions = _by_identity(before.get("extensions"))
    for identity, extension in _by_identity(after.get("extensions")).items():
        if identity not in before_extensions and extension.get("required") is True:
            found.append("breaking")

    before_types = _types_by_identity(before)
    after_types = _types_by_identity(after)
    for identity, definition in after_types.items():
        was = before_types.get(identity)
        if was is None:
            found.append("additive")
            continue
        if was.get("kind") != definition.get("kind"):
            found.append("breaking")
        for member in ("scalar", "target", "items", "values", "unknownPolicy"):
            if was.get(member) != definition.get(member):
                found.append(
                    "patch"
                    if member == "target"
                    and _resolves_alike(
                        before_types,
                        after_types,
                        was.get(member),
                        definition.get(member),
                    )
                    else "breaking"
                )
        _classify_fields(was, definition, before_types, after_types, policy, found)

        before_variants = _by_identity(was.get("variants"))
        after_variants = _by_identity(definition.get("variants"))
        for variant in after_variants:
            if variant not in before_variants:
                found.append("conditional")
        for variant in before_variants:
            if variant not in after_variants:
                found.append("breaking")

        before_edges = _by_identity(was.get("relationships"))
        after_edges = _by_identity(definition.get("relationships"))
        for edge in after_edges:
            if edge not in before_edges:
                found.append("conditional")
        for edge in before_edges:
            if edge not in after_edges:
                found.append("breaking")

        before_operations = _by_identity(was.get("operations"))
        after_operations = _by_identity(definition.get("operations"))
        for operation, declaration in after_operations.items():
            prior = before_operations.get(operation)
            if prior is None:
                found.append("additive")
            elif reader.canonical(prior.get("params")) != reader.canonical(
                declaration.get("params")
            ) or prior.get("returns") != declaration.get("returns"):
                found.append("breaking")
        for operation in before_operations:
            if operation not in after_operations:
                found.append("breaking")

        before_constraints = _by_identity(was.get("constraints"))
        after_constraints = _by_identity(definition.get("constraints"))
        for constraint, declaration in after_constraints.items():
            prior = before_constraints.get(constraint)
            if prior is None:
                found.append("conditional")
            elif reader.canonical(prior.get("operands")) != reader.canonical(
                declaration.get("operands")
            ):
                found.append("conditional")
        for constraint in before_constraints:
            if constraint not in after_constraints:
                found.append("breaking")

        for member in set(was) | set(definition):
            if member in CLASSIFIED_TYPE_MEMBERS:
                continue
            if reader.canonical(was.get(member)) != reader.canonical(
                definition.get(member)
            ):
                found.append("unknown")

    for identity in before_types:
        if identity not in after_types:
            found.append("breaking")

    return _worst(found)


def answer(case: dict[str, Any]) -> dict[str, Any]:
    """One adapter result for one materialized case."""
    bundle = case["input"]
    ir = bundle.get("ir") if isinstance(bundle, dict) else None
    schema_rows = schema_diagnostics(bundle)
    if schema_rows:
        rows = [
            {
                "code": "agent-ix.semantic-ir.SCHEMA_VIOLATION",
                "pointer": row["pointer"],
                "message": row["message"],
            }
            for row in schema_rows
        ]
    else:
        rows = [
            {
                "code": row["code"],
                "pointer": pointer("/ir", row["path"]),
                "message": row["message"],
            }
            for row in reader.read_semantic_ir(ir, _graph_exports(bundle))
            # The shared reader's identity rule sees types only; this adapter
            # decides identity uniqueness over the whole document instead, and
            # two rules for one obligation would report one defect twice.
            if not row["code"].endswith("DUPLICATE_IDENTITY")
        ]
        rows = [_deepen(row) for row in rows]
        rows.extend(supplementary(bundle, ir))
        rows = list({(row["pointer"], row["code"]): row for row in rows}.values())
    rows.sort(key=lambda row: (row["pointer"], row["code"]))
    result: dict[str, Any] = {
        "adapter": ADAPTER_ID,
        "adapterVersion": ADAPTER_BASE_VERSION,
        "caseId": case["caseId"],
        "support": "supported",
        "resultState": "invalid" if rows else "success",
        "diagnostics": render(bundle, rows),
        "normalized": reader.normalize(ir),
    }
    if case["kind"] == "compatibility":
        before = case["before"]
        before_invalid = (
            bool(schema_diagnostics(before))
            or bool(
                reader.read_semantic_ir(
                    before.get("ir") if isinstance(before, dict) else None,
                    _graph_exports(before),
                )
            )
            or bool(
                supplementary(
                    before, before.get("ir") if isinstance(before, dict) else None
                )
            )
        )
        result["classification"] = (
            "invalid"
            if before_invalid or result["resultState"] == "invalid"
            else classify(before, bundle)
        )
    return result


def _graph_exports(bundle: Any) -> set[str]:
    """The selected package graph's exported type identities."""
    graph = bundle.get("packageGraph") if isinstance(bundle, dict) else None
    packages = graph.get("packages") if isinstance(graph, dict) else None
    if not isinstance(packages, list):
        return set()
    return {
        identity
        for package in packages
        if isinstance(package, dict)
        for identity in (package.get("exports") or [])
        if isinstance(identity, str)
    }


def main() -> int:
    directory = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".cases")
    index = json.loads((directory / "index.json").read_text())
    results = [
        answer(json.loads((directory / row["path"]).read_text()))
        for row in index["cases"]
    ]
    sys.stdout.write(json.dumps(results) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
