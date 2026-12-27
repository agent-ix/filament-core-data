/* Bounded JSON reader, checker and writer for generated C99 types. No heap. */
#ifndef AGX_RUNTIME_H
#define AGX_RUNTIME_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The instructions of the longest pattern program of this package. A match uses
   16 bytes of stack for each. */
#define AGX_PROGRAM_MAX @PROGRAM_MAX@
/* The longest JSON number the reader takes. */
#define AGX_NUMBER_MAX 1100
#define AGX_PATH_MAX 256
/* The members of the largest record of this package, at least 1. */
#define AGX_FIELDS_MAX @FIELDS_MAX@

#define AGX_CAPACITY_EXCEEDED "@CAPACITY_EXCEEDED@"
#define AGX_SUBSET_VIOLATION "agent-ix.instance.SUBSET_VIOLATION"
#define AGX_UNKNOWN_REQUIRED_EXTENSION "agent-ix.semantic-ir.UNKNOWN_REQUIRED_EXTENSION"

typedef enum {
  AGX_OK = 0,
  AGX_SYNTAX,   /* not JSON */
  AGX_TYPE,     /* another JSON type, or a member missing, unknown or repeated */
  AGX_VALUE,    /* a constraint of the model refuses the value */
  AGX_CAPACITY  /* the model may admit the value, the chosen bounds do not hold it */
} agx_status;

typedef struct {
  agx_status status;
  const char *code;    /* the registered instance code, or NULL */
  const char *reason;
  size_t offset;       /* byte offset in the JSON text; 0 from validate */
  char path[AGX_PATH_MAX]; /* JSON pointer, cut at the buffer's end */
} agx_error;

/* Whether an optional or nullable member is absent, null or present. */
typedef enum { AGX_ABSENT = 0, AGX_NULL = 1, AGX_PRESENT = 2 } agx_presence;

typedef enum {
  AGX_CHAR, AGX_ANY_UNIT, AGX_CLASS, AGX_BOL, AGX_EOL, AGX_SPLIT, AGX_JUMP, AGX_MATCH
} agx_opcode;

typedef struct { uint16_t low, high; } agx_range;

/* CHAR: a. CLASS: ranges, a their count, b negated. SPLIT: a, b. JUMP: a. */
typedef struct {
  agx_opcode op;
  uint32_t a, b;
  const agx_range *ranges;
} agx_instruction;

typedef enum {
  AGX_CHECK_MIN, AGX_CHECK_MAX, AGX_CHECK_EXCLUSIVE_MIN, AGX_CHECK_EXCLUSIVE_MAX,
  AGX_CHECK_MIN_LENGTH, AGX_CHECK_MAX_LENGTH, AGX_CHECK_PATTERN, AGX_CHECK_PROVED,
  AGX_CHECK_ENUM, AGX_CHECK_NOT_ENUM, AGX_CHECK_NONEMPTY, AGX_CHECK_UNIQUE
} agx_check_kind;

/* Bounds and enumerated values are JSON-free text in the subject's own form. */
typedef struct {
  agx_check_kind kind;
  const char *text;             /* one bound */
  uint64_t length;              /* a length, or the count of values or program */
  const char *const *values;
  const agx_instruction *program;
  bool (*proved)(const char *text, size_t length);
} agx_check;

typedef enum {
  AGX_KIND_BOOL,     /* bool */
  AGX_KIND_INT64,    /* int64_t */
  AGX_KIND_FLOAT32,  /* float */
  AGX_KIND_FLOAT64,  /* double */
  AGX_KIND_TEXT,     /* struct { uint32_t len; char data[capacity + 1]; } */
  AGX_KIND_BYTES,    /* struct { uint32_t len; uint8_t data[capacity]; } */
  AGX_KIND_RAW,      /* as TEXT, holding JSON */
  AGX_KIND_ENUM,     /* int32_t, an index into names */
  AGX_KIND_RECORD,
  AGX_KIND_UNION,    /* struct { int32_t kind; union as; }, an index into variants */
  AGX_KIND_SEQUENCE, /* struct { uint32_t len; T items[capacity]; } */
  AGX_KIND_MAP,      /* struct { uint32_t len; struct { K key; V value; } items[capacity]; } */
  AGX_KIND_NODE      /* uint32_t, an index into a pool of the package */
} agx_kind;

typedef enum {
  AGX_TEXT_PLAIN, AGX_TEXT_INTEGER, AGX_TEXT_DECIMAL, AGX_TEXT_DATE, AGX_TEXT_DATE_TIME
} agx_text_form;

typedef struct agx_type agx_type;

typedef struct {
  const char *name;
  const agx_type *type;      /* of the member, or of its sequence */
  size_t offset;
  size_t presence;           /* offset of the agx_presence */
  bool has_presence, optional, nullable;
  const char *default_json;  /* read when the member is absent, or NULL */
  bool identity;             /* one of the members a by_identity record compares */
} agx_field;

typedef struct { uint32_t part, whole; } agx_subset; /* indexes of fields */

typedef struct {
  const char *name;
  const agx_type *payload; /* NULL for a variant without one */
  /* The last variant of an open type has a NULL name: its payload is the whole
     JSON of the value as RAW, or the unknown name as TEXT where the type is bare. */
} agx_variant;

struct agx_type {
  agx_kind kind;
  size_t size;               /* sizeof the C type */
  uint32_t capacity;         /* bytes of text, or items */
  bool exact;                /* the model itself admits nothing beyond capacity */
  uint32_t lower;            /* the fewest items */
  agx_text_form form;
  uint32_t precision, scale; /* of a decimal; precision 0 is none */
  bool wire_text;            /* an INT64 written as a decimal string */
  bool by_identity;          /* a record equals another when its identity members do */
  const agx_check *checks;
  size_t check_count;
  const agx_type *item;      /* of a sequence, a map's value, or a node's target */
  const agx_type *key;
  size_t items;              /* offset of items, or of a union's payload */
  size_t stride;
  size_t value;              /* offset of the value in a map entry */
  const agx_field *fields;
  size_t field_count;
  const agx_subset *subsets;
  size_t subset_count;
  const agx_type *extra;     /* RAW type of the unknown members, or NULL */
  size_t extra_offset;
  const agx_variant *variants;
  size_t variant_count;
  bool bare;                 /* an open enumeration: the variants are names alone */
  const char *const *names;
  size_t name_count;
  size_t pool_used, pool_nodes; /* offsets of a node pool in the pools struct */
};

/* `pools` is the package's pools struct, zeroed before its first use, or NULL
   where the type has no node. Decoded nodes are added to those already there.
   `offset` is 0 where a check refuses. A failed decode leaves *value unspecified. */
bool agx_decode(const agx_type *type, const char *json, size_t length, uint32_t depth,
                void *value, void *pools, agx_error *error);
bool agx_validate(const agx_type *type, const void *value, const void *pools, uint32_t depth,
                  agx_error *error);
/* Validates, then writes the JSON and a NUL. A buffer too small is AGX_CAPACITY
   with no code. */
bool agx_encode(const agx_type *type, const void *value, const void *pools, uint32_t depth,
                char *buffer, size_t capacity, size_t *written, agx_error *error);

bool agx_match(const agx_instruction *program, size_t count, const char *text, size_t length);
bool agx_proved_source_locus_path(const char *text, size_t length);
/* Whether an extension may be read past: it is optional, or declared with its
   capability admitted. `capability` is NULL where it names none. */
bool agx_extension_decide(const char *identity, bool required, const char *capability,
                          const char *const *declared, size_t declared_count,
                          const char *const *admitted, size_t admitted_count, agx_error *error);
/* Compares canonical integers. */
int agx_int_cmp(const char *left, size_t left_length, const char *right, size_t right_length);
/* Compares decimals by value. */
int agx_decimal_cmp(const char *left, size_t left_length, const char *right, size_t right_length);

#ifdef __cplusplus
}
#endif
#endif
