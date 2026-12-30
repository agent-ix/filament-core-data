#include "agx_runtime.h"

#include <float.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
  const char *json;
  size_t length, at;
  uint32_t depth;
  char *pools;
  agx_error *error;
} reader;

typedef struct {
  char *buffer;
  size_t capacity, length;
  const char *pools;
  agx_error *error;
} writer;

static bool fail(agx_error *error, agx_status status, const char *code, const char *reason,
                 size_t offset) {
  error->status = status;
  error->code = code;
  error->reason = reason;
  error->offset = offset;
  return false;
}

static bool refuse(reader *in, agx_status status, const char *reason) {
  return fail(in->error, status, status == AGX_CAPACITY ? AGX_CAPACITY_EXCEEDED : NULL, reason,
              in->at);
}

static void path_add(agx_error *error, char byte) {
  size_t end = strlen(error->path);
  if (end + 1 < AGX_PATH_MAX) {
    error->path[end] = byte;
    error->path[end + 1] = '\0';
  }
}

static size_t path_name(agx_error *error, const char *name, size_t length) {
  size_t mark = strlen(error->path), i;
  path_add(error, '/');
  for (i = 0; i < length; i++) {
    if (name[i] == '~' || name[i] == '/') {
      path_add(error, '~');
      path_add(error, name[i] == '~' ? '0' : '1');
    } else {
      path_add(error, name[i]);
    }
  }
  return mark;
}

static size_t path_index(agx_error *error, uint32_t index) {
  char digits[12];
  int length = snprintf(digits, sizeof digits, "%lu", (unsigned long)index);
  return path_name(error, digits, (size_t)length);
}

static void begin(agx_error *error) {
  memset(error, 0, sizeof *error);
}

/* ---- text ---- */

static bool digit(char byte) { return byte >= '0' && byte <= '9'; }

/* The bytes of the UTF-8 character at `text`, or 0. */
static size_t utf8(const char *text, size_t length, uint32_t *code) {
  const unsigned char *b = (const unsigned char *)text;
  size_t size, i;
  uint32_t value;
  if (length == 0) return 0;
  if (b[0] < 0x80) {
    *code = b[0];
    return 1;
  }
  if (b[0] >= 0xC2 && b[0] <= 0xDF) {
    size = 2;
    value = b[0] & 0x1Fu;
  } else if (b[0] >= 0xE0 && b[0] <= 0xEF) {
    size = 3;
    value = b[0] & 0x0Fu;
  } else if (b[0] >= 0xF0 && b[0] <= 0xF4) {
    size = 4;
    value = b[0] & 0x07u;
  } else {
    return 0;
  }
  if (length < size) return 0;
  for (i = 1; i < size; i++) {
    if ((b[i] & 0xC0u) != 0x80u) return 0;
    value = (value << 6) | (b[i] & 0x3Fu);
  }
  if ((size == 3 && value < 0x800u) || (size == 4 && value < 0x10000u) || value > 0x10FFFFu ||
      (value >= 0xD800u && value <= 0xDFFFu))
    return 0;
  *code = value;
  return size;
}

/* The code points of the text, or SIZE_MAX when it is not UTF-8. */
static size_t code_points(const char *text, size_t length) {
  size_t at = 0, count = 0, size;
  uint32_t code;
  while (at < length) {
    size = utf8(text + at, length - at, &code);
    if (size == 0) return SIZE_MAX;
    at += size;
    count++;
  }
  return count;
}

typedef struct {
  uint32_t list[2][AGX_PROGRAM_MAX];
  size_t count[2];
  uint32_t stack[AGX_PROGRAM_MAX + 1];
  uint32_t mark[AGX_PROGRAM_MAX];
} threads;

/* Follows every instruction that takes no unit, each once a position. */
static bool follow(const agx_instruction *program, threads *run, int side, uint32_t pc,
                   uint32_t position, bool start, bool end) {
  size_t top = 0;
  if (run->mark[pc] == position) return false;
  run->mark[pc] = position;
  run->stack[top++] = pc;
  while (top > 0) {
    uint32_t next[2];
    int count = 0, i;
    pc = run->stack[--top];
    switch (program[pc].op) {
      case AGX_MATCH: return true;
      case AGX_SPLIT:
        next[count++] = program[pc].a;
        next[count++] = program[pc].b;
        break;
      case AGX_JUMP: next[count++] = program[pc].a; break;
      case AGX_BOL:
        if (start) next[count++] = pc + 1;
        break;
      case AGX_EOL:
        if (end) next[count++] = pc + 1;
        break;
      default: run->list[side][run->count[side]++] = pc; break;
    }
    for (i = 0; i < count; i++) {
      if (run->mark[next[i]] != position) {
        run->mark[next[i]] = position;
        run->stack[top++] = next[i];
      }
    }
  }
  return false;
}

static bool takes(const agx_instruction *step, uint16_t unit) {
  uint32_t i;
  switch (step->op) {
    case AGX_CHAR: return step->a == unit;
    case AGX_ANY_UNIT:
      return unit != 0x000A && unit != 0x000D && unit != 0x2028 && unit != 0x2029;
    case AGX_CLASS:
      for (i = 0; i < step->a; i++)
        if (unit >= step->ranges[i].low && unit <= step->ranges[i].high) return step->b == 0;
      return step->b != 0;
    default: return false;
  }
}

/* A search over UTF-16 units: the pattern matches anywhere unless it is anchored. */
bool agx_match(const agx_instruction *program, size_t count, const char *text, size_t length) {
  threads run;
  size_t at = 0;
  uint32_t position = 1;
  uint16_t low = 0;
  int side = 0;
  if (count == 0 || count > AGX_PROGRAM_MAX) return false;
  memset(run.mark, 0, count * sizeof run.mark[0]);
  run.count[0] = run.count[1] = 0;
  for (;;) {
    bool last = at >= length && low == 0;
    uint16_t unit;
    size_t i;
    if (follow(program, &run, side, 0, position, position == 1, last)) return true;
    if (last) return false;
    if (low != 0) {
      unit = low;
      low = 0;
    } else {
      uint32_t code;
      size_t size = utf8(text + at, length - at, &code);
      if (size == 0) return false;
      at += size;
      if (code >= 0x10000u) {
        unit = (uint16_t)(0xD800u + ((code - 0x10000u) >> 10));
        low = (uint16_t)(0xDC00u + ((code - 0x10000u) & 0x3FFu));
      } else {
        unit = (uint16_t)code;
      }
    }
    position++;
    run.count[1 - side] = 0;
    for (i = 0; i < run.count[side]; i++) {
      uint32_t pc = run.list[side][i];
      if (takes(&program[pc], unit) &&
          follow(program, &run, 1 - side, pc + 1, position, false, at >= length && low == 0))
        return true;
    }
    side = 1 - side;
  }
}

bool agx_proved_source_locus_path(const char *text, size_t length) {
  size_t i, segment = 0;
  if (length == 0 || text[0] == '/') return false;
  if (length >= 2 && text[1] == ':' &&
      ((text[0] >= 'a' && text[0] <= 'z') || (text[0] >= 'A' && text[0] <= 'Z')))
    return false;
  for (i = 0; i <= length; i++) {
    if (i == length || text[i] == '/') {
      if (i - segment == 2 && text[segment] == '.' && text[segment + 1] == '.') return false;
      segment = i + 1;
      continue;
    }
    if (text[i] == '\0' || text[i] == '\n' || text[i] == '\r' || text[i] == '\\') return false;
    if (length - i >= 3 && memcmp(text + i, "\xE2\x80", 2) == 0 &&
        (text[i + 2] == '\xA8' || text[i + 2] == '\xA9'))
      return false;
  }
  return true;
}

/* ---- exact numbers ---- */

static bool canonical_integer(const char *text, size_t length) {
  size_t i = length > 0 && text[0] == '-', first = i;
  if (i == length || (text[i] == '0' && length > 1)) return false;
  for (; i < length; i++)
    if (!digit(text[i])) return false;
  return length > first;
}

int agx_int_cmp(const char *left, size_t left_length, const char *right, size_t right_length) {
  bool negative = left_length > 0 && left[0] == '-';
  int order;
  if (negative != (right_length > 0 && right[0] == '-')) return negative ? -1 : 1;
  if (left_length != right_length)
    order = left_length < right_length ? -1 : 1;
  else
    order = memcmp(left, right, left_length);
  order = order < 0 ? -1 : order > 0;
  return negative ? -order : order;
}

typedef struct {
  const char *whole, *fraction;
  size_t whole_length, fraction_length;
  bool negative;
} decimal;

static bool decimal_parts(const char *text, size_t length, decimal *out) {
  size_t at = 0;
  memset(out, 0, sizeof *out);
  if (length > 0 && text[0] == '-') {
    out->negative = true;
    at = 1;
  }
  out->whole = text + at;
  while (at < length && digit(text[at])) at++;
  out->whole_length = (size_t)(text + at - out->whole);
  out->fraction = text + at;
  if (out->whole_length == 0 || (out->whole_length > 1 && out->whole[0] == '0')) return false;
  if (at == length) return true;
  if (text[at] != '.') return false;
  out->fraction = text + ++at;
  while (at < length && digit(text[at])) at++;
  out->fraction_length = (size_t)(text + at - out->fraction);
  return at == length && out->fraction_length > 0;
}

static bool decimal_zero(const decimal *value) {
  size_t i;
  if (value->whole_length != 1 || value->whole[0] != '0') return false;
  for (i = 0; i < value->fraction_length; i++)
    if (value->fraction[i] != '0') return false;
  return true;
}

int agx_decimal_cmp(const char *left, size_t left_length, const char *right,
                    size_t right_length) {
  decimal a, b;
  size_t i;
  int order = 0;
  bool negative;
  (void)decimal_parts(left, left_length, &a);
  (void)decimal_parts(right, right_length, &b);
  a.negative = a.negative && !decimal_zero(&a);
  b.negative = b.negative && !decimal_zero(&b);
  if (a.negative != b.negative) return a.negative ? -1 : 1;
  negative = a.negative;
  if (a.whole_length != b.whole_length) {
    order = a.whole_length < b.whole_length ? -1 : 1;
  } else {
    order = memcmp(a.whole, b.whole, a.whole_length);
    for (i = 0; order == 0 && (i < a.fraction_length || i < b.fraction_length); i++) {
      char x = i < a.fraction_length ? a.fraction[i] : '0';
      char y = i < b.fraction_length ? b.fraction[i] : '0';
      order = x - y;
    }
  }
  order = order < 0 ? -1 : order > 0;
  return negative ? -order : order;
}

/* ---- dates ---- */

typedef struct {
  int64_t second; /* of a calendar whose days hold 86401 seconds */
  const char *fraction;
  size_t fraction_length;
} instant;

static int64_t number_of(const char *text, size_t count) {
  int64_t value = 0;
  while (count-- > 0) {
    if (!digit(*text)) return -1;
    value = value * 10 + (*text++ - '0');
  }
  return value;
}

/* Days since 1970-01-01 of a YYYY-MM-DD, in *days. */
static bool civil(const char *text, int64_t *days) {
  static const int lengths[] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
  int64_t year = number_of(text, 4), month = number_of(text + 5, 2), day = number_of(text + 8, 2);
  int64_t era, in_era, shifted;
  bool leap;
  if (text[4] != '-' || text[7] != '-' || year < 0 || month < 1 || month > 12 || day < 1)
    return false;
  leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
  if (day > lengths[month - 1] + (month == 2 && leap)) return false;
  year += month <= 2 ? 399 : 400; /* keeps year zero positive */
  era = year / 400;
  in_era = year % 400;
  shifted = month + (month > 2 ? -3 : 9);
  *days = (era - 1) * 146097 + in_era * 365 + in_era / 4 - in_era / 100 +
          (153 * shifted + 2) / 5 + day - 1 - 719468;
  return true;
}

static bool date_instant(const char *text, size_t length, instant *out) {
  int64_t days;
  if (length != 10 || !civil(text, &days)) return false;
  out->second = days * 86401;
  out->fraction = text;
  out->fraction_length = 0;
  return true;
}

static bool date_time_instant(const char *text, size_t length, instant *out) {
  int64_t days, hour, minute, second, total, day;
  size_t at = 19;
  if (length < 20 || !civil(text, &days) || (text[10] != 'T' && text[10] != 't') ||
      text[13] != ':' || text[16] != ':')
    return false;
  hour = number_of(text + 11, 2);
  minute = number_of(text + 14, 2);
  second = number_of(text + 17, 2);
  if (hour < 0 || hour > 23 || minute < 0 || minute > 59 || second < 0 || second > 60)
    return false;
  out->fraction = text + at;
  out->fraction_length = 0;
  if (text[at] == '.') {
    out->fraction = text + ++at;
    while (at < length && digit(text[at])) at++;
    out->fraction_length = (size_t)(text + at - out->fraction);
    if (out->fraction_length == 0) return false;
    while (out->fraction_length > 0 && out->fraction[out->fraction_length - 1] == '0')
      out->fraction_length--;
  }
  total = days * 86400 + hour * 3600 + minute * 60 + second;
  if (length - at == 1 && (text[at] == 'Z' || text[at] == 'z')) {
    /* UTC */
  } else if (length - at == 6 && (text[at] == '+' || text[at] == '-') && text[at + 3] == ':') {
    hour = number_of(text + at + 1, 2);
    minute = number_of(text + at + 4, 2);
    if (hour < 0 || hour > 23 || minute < 0 || minute > 59) return false;
    total -= (text[at] == '+' ? 1 : -1) * (hour * 3600 + minute * 60);
  } else {
    return false;
  }
  day = total / 86400 - (total % 86400 < 0);
  if (second == 60) { /* a leap second ends a UTC day */
    if (total % 86400 != 0) return false;
    out->second = (day - 1) * 86401 + 86400;
  } else {
    out->second = day * 86401 + (total - day * 86400);
  }
  return true;
}

static int instant_cmp(const instant *left, const instant *right) {
  size_t shorter = left->fraction_length < right->fraction_length ? left->fraction_length
                                                                  : right->fraction_length;
  int order;
  if (left->second != right->second) return left->second < right->second ? -1 : 1;
  order = memcmp(left->fraction, right->fraction, shorter);
  if (order != 0) return order < 0 ? -1 : 1;
  return left->fraction_length < right->fraction_length
             ? -1
             : left->fraction_length > right->fraction_length;
}

static bool form_holds(const agx_type *type, const char *text, size_t length) {
  decimal parts;
  instant when;
  size_t digits;
  switch (type->form) {
    case AGX_TEXT_INTEGER: return canonical_integer(text, length);
    case AGX_TEXT_DATE: return date_instant(text, length, &when) && number_of(text, 4) > 0;
    case AGX_TEXT_DATE_TIME: return date_time_instant(text, length, &when);
    case AGX_TEXT_DECIMAL:
      if (!decimal_parts(text, length, &parts) || (parts.negative && decimal_zero(&parts)))
        return false;
      if (type->precision == 0) return true;
      digits = parts.whole[0] == '0' ? 0 : parts.whole_length;
      return parts.fraction_length <= type->scale && digits + type->scale <= type->precision;
    default: return true;
  }
}

static int form_cmp(agx_text_form form, const char *left, size_t left_length, const char *right,
                    size_t right_length) {
  instant a, b;
  size_t shorter = left_length < right_length ? left_length : right_length;
  int order;
  switch (form) {
    case AGX_TEXT_INTEGER: return agx_int_cmp(left, left_length, right, right_length);
    case AGX_TEXT_DECIMAL: return agx_decimal_cmp(left, left_length, right, right_length);
    case AGX_TEXT_DATE:
      (void)date_instant(left, left_length, &a);
      (void)date_instant(right, right_length, &b);
      return instant_cmp(&a, &b);
    case AGX_TEXT_DATE_TIME:
      (void)date_time_instant(left, left_length, &a);
      (void)date_time_instant(right, right_length, &b);
      return instant_cmp(&a, &b);
    default:
      order = memcmp(left, right, shorter);
      if (order != 0) return order < 0 ? -1 : 1;
      return left_length < right_length ? -1 : left_length > right_length;
  }
}

/* ---- reading JSON ---- */

static void space(reader *in) {
  while (in->at < in->length && (in->json[in->at] == ' ' || in->json[in->at] == '\t' ||
                                 in->json[in->at] == '\n' || in->json[in->at] == '\r'))
    in->at++;
}

/* The next byte that is no space, or '\0'. */
static char peek(reader *in) {
  space(in);
  return in->at < in->length ? in->json[in->at] : '\0';
}

static bool eat(reader *in, char byte) {
  if (peek(in) != byte) return false;
  in->at++;
  return true;
}

static bool word(reader *in, const char *text) {
  size_t length = strlen(text);
  if (peek(in) != text[0] || in->length - in->at < length ||
      memcmp(in->json + in->at, text, length) != 0)
    return false;
  in->at += length;
  return true;
}

static bool hex4(reader *in, uint32_t *unit) {
  int i;
  *unit = 0;
  for (i = 0; i < 4; i++, in->at++) {
    char byte = in->at < in->length ? in->json[in->at] : '\0';
    uint32_t value;
    if (digit(byte)) value = (uint32_t)(byte - '0');
    else if (byte >= 'a' && byte <= 'f') value = (uint32_t)(byte - 'a' + 10);
    else if (byte >= 'A' && byte <= 'F') value = (uint32_t)(byte - 'A' + 10);
    else return refuse(in, AGX_SYNTAX, "a \\u escape needs four hexadecimal digits");
    *unit = *unit * 16 + value;
  }
  return true;
}

/* The next character inside a string as UTF-8; *size is 0 at the closing quote. */
static bool character(reader *in, char out[4], size_t *size) {
  uint32_t code, low;
  char byte;
  if (in->at >= in->length) return refuse(in, AGX_SYNTAX, "a string is not closed");
  byte = in->json[in->at];
  if (byte == '"') {
    in->at++;
    *size = 0;
    return true;
  }
  if ((unsigned char)byte < 0x20) return refuse(in, AGX_SYNTAX, "a control character in a string");
  if (byte != '\\') {
    *size = utf8(in->json + in->at, in->length - in->at, &code);
    if (*size == 0) return refuse(in, AGX_SYNTAX, "a string is not UTF-8");
    memcpy(out, in->json + in->at, *size);
    in->at += *size;
    return true;
  }
  in->at++;
  byte = in->at < in->length ? in->json[in->at++] : '\0';
  *size = 1;
  switch (byte) {
    case '"': case '\\': case '/': out[0] = byte; return true;
    case 'b': out[0] = '\b'; return true;
    case 'f': out[0] = '\f'; return true;
    case 'n': out[0] = '\n'; return true;
    case 'r': out[0] = '\r'; return true;
    case 't': out[0] = '\t'; return true;
    case 'u': break;
    default: return refuse(in, AGX_SYNTAX, "an unknown escape in a string");
  }
  if (!hex4(in, &code)) return false;
  if (code >= 0xD800u && code <= 0xDFFFu) {
    if (code >= 0xDC00u || in->length - in->at < 2 || in->json[in->at] != '\\' ||
        in->json[in->at + 1] != 'u')
      return refuse(in, AGX_SYNTAX, "a lone surrogate in a string");
    in->at += 2;
    if (!hex4(in, &low)) return false;
    if (low < 0xDC00u || low > 0xDFFFu)
      return refuse(in, AGX_SYNTAX, "a lone surrogate in a string");
    code = 0x10000u + ((code - 0xD800u) << 10) + (low - 0xDC00u);
  }
  if (code < 0x80u) {
    out[0] = (char)code;
  } else if (code < 0x800u) {
    *size = 2;
    out[0] = (char)(0xC0u | (code >> 6));
    out[1] = (char)(0x80u | (code & 0x3Fu));
  } else if (code < 0x10000u) {
    *size = 3;
    out[0] = (char)(0xE0u | (code >> 12));
    out[1] = (char)(0x80u | ((code >> 6) & 0x3Fu));
    out[2] = (char)(0x80u | (code & 0x3Fu));
  } else {
    *size = 4;
    out[0] = (char)(0xF0u | (code >> 18));
    out[1] = (char)(0x80u | ((code >> 12) & 0x3Fu));
    out[2] = (char)(0x80u | ((code >> 6) & 0x3Fu));
    out[3] = (char)(0x80u | (code & 0x3Fu));
  }
  return true;
}

static bool open_string(reader *in) {
  return eat(in, '"') || refuse(in, AGX_TYPE, "a string is expected");
}

/* Reads a string into `out`. A longer one sets *full and is read to its end. */
static bool string(reader *in, char *out, size_t capacity, size_t *length, bool *full) {
  char bytes[4];
  size_t size;
  *length = 0;
  *full = false;
  if (!open_string(in)) return false;
  for (;;) {
    if (!character(in, bytes, &size)) return false;
    if (size == 0) return true;
    if (*full || capacity - *length < size) {
      *full = true;
      continue;
    }
    memcpy(out + *length, bytes, size);
    *length += size;
  }
}

/* Reads a string and compares it with each of `count` names. */
static bool name_among(reader *in, const void *names, size_t stride, size_t count, size_t *found) {
  size_t start = in->at, i;
  char bytes[4];
  size_t size;
  *found = count;
  for (i = 0; i <= count; i++) {
    const char *name = NULL;
    size_t at = 0, length;
    bool same = i < count;
    if (same) {
      memcpy(&name, (const char *)names + i * stride, sizeof name);
      length = strlen(name);
    } else {
      length = 0;
    }
    in->at = start;
    if (!open_string(in)) return false;
    for (;;) {
      if (!character(in, bytes, &size)) return false;
      if (size == 0) break;
      if (same && length - at >= size && memcmp(name + at, bytes, size) == 0) at += size;
      else same = false;
    }
    if (same && at == length) {
      *found = i;
      return true;
    }
  }
  return true;
}

/* The JSON number at the reader, as written. */
static bool number(reader *in, const char **text, size_t *length, bool *integer) {
  size_t start;
  char first = peek(in);
  if (first != '-' && !digit(first)) return refuse(in, AGX_TYPE, "a number is expected");
  start = in->at;
  *integer = true;
#define AGX_BYTE (in->at < in->length ? in->json[in->at] : '\0')
  if (first == '-') in->at++;
  if (!digit(AGX_BYTE)) return refuse(in, AGX_SYNTAX, "a number needs a digit");
  if (AGX_BYTE == '0') in->at++;
  else while (digit(AGX_BYTE)) in->at++;
  if (digit(AGX_BYTE)) return refuse(in, AGX_SYNTAX, "a number starts with a zero");
  if (AGX_BYTE == '.') {
    *integer = false;
    in->at++;
    if (!digit(AGX_BYTE)) return refuse(in, AGX_SYNTAX, "a fraction needs a digit");
    while (digit(AGX_BYTE)) in->at++;
  }
  if (AGX_BYTE == 'e' || AGX_BYTE == 'E') {
    *integer = false;
    in->at++;
    if (AGX_BYTE == '+' || AGX_BYTE == '-') in->at++;
    if (!digit(AGX_BYTE)) return refuse(in, AGX_SYNTAX, "an exponent needs a digit");
    while (digit(AGX_BYTE)) in->at++;
  }
#undef AGX_BYTE
  *text = in->json + start;
  *length = in->at - start;
  return true;
}

/* strtod with the point of the current locale. */
static bool to_double(const char *text, size_t length, double *value) {
  char copy[AGX_NUMBER_MAX + 16];
  const char *point = localeconv()->decimal_point;
  size_t used = 0, i, width = strlen(point);
  if (length > AGX_NUMBER_MAX || width > 8) return false;
  for (i = 0; i < length; i++) {
    if (text[i] == '.') {
      memcpy(copy + used, point, width);
      used += width;
    } else {
      copy[used++] = text[i];
    }
  }
  copy[used] = '\0';
  *value = strtod(copy, NULL);
  return true;
}

static bool to_int64(const char *text, size_t length, int64_t *value) {
  size_t i = length > 0 && text[0] == '-';
  int64_t result = 0;
  if (!canonical_integer(text, length)) return false;
  for (; i < length; i++) {
    int step = text[i] - '0';
    if (result < (INT64_MIN + step) / 10) return false;
    result = result * 10 - step; /* negative, to hold INT64_MIN */
  }
  if (text[0] != '-') {
    if (result == INT64_MIN) return false;
    result = -result;
  }
  *value = result;
  return true;
}

static bool deeper(reader *in) {
  if (in->depth == 0) return refuse(in, AGX_CAPACITY, "the value nests deeper than the depth bound");
  in->depth--;
  return true;
}

/* Passes over any JSON value. */
static bool skip(reader *in) {
  char bytes[4];
  size_t size = 1, length;
  const char *text;
  bool integer;
  char first = peek(in);
  if (first == '"') {
    in->at++;
    while (size != 0)
      if (!character(in, bytes, &size)) return false;
    return true;
  }
  if (first == '{' || first == '[') {
    char close = first == '{' ? '}' : ']';
    in->at++;
    if (!deeper(in)) return false;
    if (!eat(in, close)) {
      do {
        if (first == '{') {
          if (peek(in) != '"') return refuse(in, AGX_SYNTAX, "a member name is expected");
          if (!skip(in)) return false;
          if (!eat(in, ':')) return refuse(in, AGX_SYNTAX, "a colon is expected");
        }
        if (!skip(in)) return false;
      } while (eat(in, ','));
      if (!eat(in, close)) return refuse(in, AGX_SYNTAX, "a comma or the end is expected");
    }
    in->depth++;
    return true;
  }
  if (first == '-' || digit(first)) return number(in, &text, &length, &integer);
  return word(in, "null") || word(in, "true") || word(in, "false") ||
         refuse(in, AGX_SYNTAX, "a JSON value is expected");
}

/* ---- equality ---- */

#define AGX_AT(base, offset) ((const char *)(base) + (offset))
#define AGX_IN(base, offset) ((char *)(base) + (offset))

static uint32_t count_of(const void *value) { return *(const uint32_t *)value; }
static const char *text_of(const void *value) { return AGX_AT(value, sizeof(uint32_t)); }

static bool same_string(reader left, reader right) {
  char a[4], b[4];
  size_t m = 1, n = 1;
  if (!open_string(&left) || !open_string(&right)) return false;
  while (m != 0) {
    if (!character(&left, a, &m) || !character(&right, b, &n)) return false;
    if (m != n || memcmp(a, b, m) != 0) return false;
  }
  return true;
}

/* Moves `in`, inside an object at its first name or later, to the value of the
   member `name` names. */
static bool seek(reader *in, const reader *name) {
  while (peek(in) == '"') {
    bool found = same_string(*in, *name);
    if (!skip(in) || !eat(in, ':')) return false;
    if (found) return true;
    if (!skip(in) || !eat(in, ',')) return false;
  }
  return false;
}

static reader reader_of(const char *json, size_t length, agx_error *error) {
  reader in;
  in.json = json;
  in.length = length;
  in.at = 0;
  in.depth = UINT32_MAX;
  in.pools = NULL;
  in.error = error;
  return in;
}

/* The digits of an integer that 64 bits hold, signed or not. */
static bool fits_integer(const char *text, size_t length) {
  if (!canonical_integer(text, length)) return false;
  if (text[0] == '-') return agx_int_cmp(text, length, "-9223372036854775808", 20) >= 0;
  return agx_int_cmp(text, length, "18446744073709551615", 20) <= 0;
}

/* Two numbers as generated Rust holds them: an integer of 64 bits exactly, any
   other as its double. */
static bool number_equal(const char *a, size_t m, const char *b, size_t n) {
  bool whole_a = fits_integer(a, m), whole_b = fits_integer(b, n);
  char digits[400];
  double x, y;
  if (whole_a && whole_b) return agx_int_cmp(a, m, b, n) == 0;
  if (!to_double(a, m, &x) || !to_double(b, n, &y) || x != y) return false;
  if (!whole_a && !whole_b) return true;
  /* A double equals an integer only where it prints as that integer. */
  if (x > 1e20 || x < -1e20) return false;
  if (x == 0) return (whole_a ? a : b)[0] == '0';
  {
    int size = snprintf(digits, sizeof digits, "%.0f", x);
    return size > 0 && agx_int_cmp(digits, (size_t)size, whole_a ? a : b, whole_a ? m : n) == 0;
  }
}

/* Compares two well-formed JSON values as generated Rust does: the order of the
   members and every repeat of a name count, unless `unordered` says the object
   at hand holds each name once and in any order. */
static bool json_equal(reader *left, reader *right, bool unordered) {
  char first = peek(left);
  if (first == '"') return same_string(*left, *right) && skip(left) && skip(right);
  if (first == '[') {
    if (!eat(left, '[') || !eat(right, '[')) return false;
    if (eat(left, ']')) return eat(right, ']');
    do {
      if (peek(right) == ']' || !json_equal(left, right, false)) return false;
    } while (eat(left, ',') && eat(right, ','));
    return eat(left, ']') && eat(right, ']');
  }
  if (first == '{') {
    size_t mine = 0, theirs = 0;
    reader members, other;
    if (!eat(left, '{') || !eat(right, '{')) return false;
    if (!unordered) {
      if (eat(left, '}')) return eat(right, '}');
      do {
        if (peek(right) != '"' || !same_string(*left, *right)) return false;
        if (!skip(left) || !skip(right) || !eat(left, ':') || !eat(right, ':') ||
            !json_equal(left, right, false))
          return false;
      } while (eat(left, ',') && eat(right, ','));
      return eat(left, '}') && eat(right, '}');
    }
    members = *right;
    while (peek(right) == '"') {
      if (!skip(right) || !eat(right, ':') || !skip(right)) return false;
      theirs++;
      (void)eat(right, ',');
    }
    while (peek(left) == '"') {
      other = members;
      if (!seek(&other, left) || !skip(left) || !eat(left, ':') || !json_equal(left, &other, false))
        return false;
      mine++;
      (void)eat(left, ',');
    }
    return mine == theirs && eat(left, '}') && eat(right, '}');
  }
  if (first == '-' || digit(first)) {
    const char *a, *b;
    size_t m, n;
    bool whole_a, whole_b;
    return number(left, &a, &m, &whole_a) && number(right, &b, &n, &whole_b) &&
           number_equal(a, m, b, n);
  }
  return first == peek(right) && skip(left) && skip(right);
}

/* Two texts of RAW members. */
static bool raw_equal(const void *a, const void *b, bool unordered) {
  agx_error ignored;
  reader left, right;
  begin(&ignored);
  if (count_of(a) == 0 || count_of(b) == 0) return count_of(a) == count_of(b);
  left = reader_of(text_of(a), count_of(a), &ignored);
  right = reader_of(text_of(b), count_of(b), &ignored);
  return json_equal(&left, &right, unordered);
}

static bool equal(const agx_type *type, const void *a, const void *b, const char *pools) {
  uint32_t i, j;
  size_t f;
  switch (type->kind) {
    case AGX_KIND_BOOL: return *(const bool *)a == *(const bool *)b;
    case AGX_KIND_INT64: return *(const int64_t *)a == *(const int64_t *)b;
    case AGX_KIND_FLOAT32: return *(const float *)a == *(const float *)b;
    case AGX_KIND_FLOAT64: return *(const double *)a == *(const double *)b;
    case AGX_KIND_ENUM: return *(const int32_t *)a == *(const int32_t *)b;
    case AGX_KIND_TEXT:
      if (type->form == AGX_TEXT_DECIMAL)
        return agx_decimal_cmp(text_of(a), count_of(a), text_of(b), count_of(b)) == 0;
      return count_of(a) == count_of(b) && memcmp(text_of(a), text_of(b), count_of(a)) == 0;
    case AGX_KIND_BYTES:
      return count_of(a) == count_of(b) && memcmp(text_of(a), text_of(b), count_of(a)) == 0;
    case AGX_KIND_RAW: return raw_equal(a, b, false);
    case AGX_KIND_RECORD:
      for (f = 0; f < type->field_count; f++) {
        const agx_field *field = &type->fields[f];
        if (type->by_identity && !field->identity) continue;
        if (field->has_presence) {
          agx_presence left = *(const agx_presence *)AGX_AT(a, field->presence);
          if (left != *(const agx_presence *)AGX_AT(b, field->presence)) return false;
          if (left != AGX_PRESENT) continue;
        }
        if (!equal(field->type, AGX_AT(a, field->offset), AGX_AT(b, field->offset), pools))
          return false;
      }
      return type->by_identity || type->extra == NULL ||
             raw_equal(AGX_AT(a, type->extra_offset), AGX_AT(b, type->extra_offset), true);
    case AGX_KIND_UNION: {
      int32_t kind = *(const int32_t *)a;
      const agx_type *payload = type->variants[kind].payload;
      if (kind != *(const int32_t *)b) return false;
      /* An unknown variant is its tag and its value, in either order. */
      if (type->variants[kind].name == NULL && !type->bare)
        return raw_equal(AGX_AT(a, type->items), AGX_AT(b, type->items), true);
      return payload == NULL || equal(payload, AGX_AT(a, type->items), AGX_AT(b, type->items), pools);
    }
    case AGX_KIND_SEQUENCE:
      if (count_of(a) != count_of(b)) return false;
      for (i = 0; i < count_of(a); i++)
        if (!equal(type->item, AGX_AT(a, type->items + i * type->stride),
                   AGX_AT(b, type->items + i * type->stride), pools))
          return false;
      return true;
    case AGX_KIND_MAP:
      if (count_of(a) != count_of(b)) return false;
      for (i = 0; i < count_of(a); i++) {
        const char *left = AGX_AT(a, type->items + i * type->stride);
        bool found = false;
        for (j = 0; j < count_of(b) && !found; j++) {
          const char *right = AGX_AT(b, type->items + j * type->stride);
          found = equal(type->key, left, right, pools) &&
                  equal(type->item, left + type->value, right + type->value, pools);
        }
        if (!found) return false;
      }
      return true;
    case AGX_KIND_NODE: {
      const char *nodes = pools + type->pool_nodes;
      return equal(type->item, nodes + *(const uint32_t *)a * type->item->size,
                   nodes + *(const uint32_t *)b * type->item->size, pools);
    }
  }
  return false;
}

/* ---- checking a value ---- */

typedef struct {
  const char *pools;
  agx_error *error;
  uint32_t depth;
} walker;

static bool refused(walker *walk, agx_status status, const char *reason) {
  return fail(walk->error, status, status == AGX_CAPACITY ? AGX_CAPACITY_EXCEEDED : NULL, reason, 0);
}

static bool over(walker *walk, const agx_type *type, const char *reason) {
  return refused(walk, type->exact ? AGX_VALUE : AGX_CAPACITY, reason);
}

static bool descend(walker *walk) {
  if (walk->depth == 0)
    return refused(walk, AGX_CAPACITY, "the value nests deeper than the depth bound");
  walk->depth--;
  return true;
}

/* Refuses a number no double holds anywhere in a well-formed value. */
static bool finite(reader *in) {
  char first = peek(in);
  char close = first == '{' ? '}' : ']';
  if (first == '-' || digit(first)) {
    const char *text;
    size_t length;
    bool integer;
    double value;
    if (!number(in, &text, &length, &integer)) return false;
    if (length > AGX_NUMBER_MAX) return refuse(in, AGX_CAPACITY, "the number is longer than the reader takes");
    return (to_double(text, length, &value) && value <= DBL_MAX && value >= -DBL_MAX) ||
           refuse(in, AGX_VALUE, "the number is not finite");
  }
  if (first != '{' && first != '[') return skip(in);
  in->at++;
  if (eat(in, close)) return true;
  do {
    if (first == '{' && (!skip(in) || !eat(in, ':'))) return false;
    if (!finite(in)) return false;
  } while (eat(in, ','));
  return eat(in, close);
}

static bool raw_holds(walker *walk, const void *value) {
  agx_error inner;
  reader in;
  begin(&inner);
  in = reader_of(text_of(value), count_of(value), &inner);
  in.depth = walk->depth;
  if (!skip(&in))
    return refused(walk, inner.status == AGX_CAPACITY ? AGX_CAPACITY : AGX_TYPE, inner.reason);
  if (peek(&in) != '\0' || in.at != in.length)
    return refused(walk, AGX_TYPE, "text follows the JSON value");
  in.at = 0;
  return finite(&in) || refused(walk, inner.status, inner.reason);
}

static const void *field_names(const agx_type *type) {
  return type->field_count == 0 ? NULL : &type->fields[0].name;
}

static bool named(const char *name, const char *text, size_t length) {
  return strlen(name) == length && memcmp(name, text, length) == 0;
}

/* The unknown members of an open record: an object that names no known member. */
static bool extra_holds(walker *walk, const agx_type *type, const void *value) {
  agx_error inner;
  reader in;
  size_t found;
  if (count_of(value) > type->extra->capacity)
    return over(walk, type->extra, "the unknown members are longer than the raw JSON bound");
  if (count_of(value) == 0) return true;
  if (!raw_holds(walk, value)) return false;
  begin(&inner);
  in = reader_of(text_of(value), count_of(value), &inner);
  if (!eat(&in, '{')) return refused(walk, AGX_TYPE, "the unknown members are no object");
  while (peek(&in) == '"') {
    if (!name_among(&in, field_names(type), sizeof *type->fields, type->field_count, &found))
      return refused(walk, AGX_TYPE, "the unknown members are not JSON");
    if (found < type->field_count) return refused(walk, AGX_TYPE, "a member is repeated");
    (void)eat(&in, ':');
    (void)skip(&in);
    (void)eat(&in, ',');
  }
  return true;
}

static const char base64_digits[] =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/* The four digits of the `count` octets at `octets`, count from 1 to 3. */
static void base64_group(const uint8_t *octets, uint32_t count, char out[4]) {
  uint32_t bits = (uint32_t)octets[0] << 16;
  if (count > 1) bits |= (uint32_t)octets[1] << 8;
  if (count > 2) bits |= octets[2];
  out[0] = base64_digits[bits >> 18];
  out[1] = base64_digits[(bits >> 12) & 63u];
  out[2] = count > 1 ? base64_digits[(bits >> 6) & 63u] : '=';
  out[3] = count > 2 ? base64_digits[bits & 63u] : '=';
}

static bool base64_is(const uint8_t *octets, uint32_t count, const char *text) {
  uint32_t at;
  char group[4];
  if (strlen(text) != ((size_t)count + 2) / 3 * 4) return false;
  for (at = 0; at < count; at += 3, text += 4) {
    base64_group(octets + at, count - at < 3 ? count - at : 3, group);
    if (memcmp(group, text, 4) != 0) return false;
  }
  return true;
}

/* The order of the value and a bound: -1, 0, 1, or 2 where there is none. */
static int against(const agx_type *type, const void *value, const char *bound) {
  size_t length = strlen(bound);
  char digits[24];
  double left, right;
  switch (type->kind) {
    case AGX_KIND_BOOL: return *(const bool *)value == (bound[0] == 't') ? 0 : 1;
    case AGX_KIND_INT64: {
      int size = snprintf(digits, sizeof digits, "%lld", (long long)*(const int64_t *)value);
      return agx_int_cmp(digits, (size_t)size, bound, length);
    }
    case AGX_KIND_FLOAT32:
    case AGX_KIND_FLOAT64:
      left = type->kind == AGX_KIND_FLOAT32 ? (double)*(const float *)value : *(const double *)value;
      if (!to_double(bound, length, &right)) return 2;
      return left < right ? -1 : left > right;
    case AGX_KIND_BYTES:
      return base64_is((const uint8_t *)text_of(value), count_of(value), bound) ? 0 : 1;
    default: return form_cmp(type->form, text_of(value), count_of(value), bound, length);
  }
}

static bool among(const agx_type *type, const void *value, const agx_check *check) {
  uint64_t i;
  for (i = 0; i < check->length; i++) {
    if (type->kind == AGX_KIND_TEXT && type->form != AGX_TEXT_DECIMAL
            ? named(check->values[i], text_of(value), count_of(value))
            : against(type, value, check->values[i]) == 0)
      return true;
  }
  return false;
}

static bool check_holds(walker *walk, const agx_type *type, const void *value,
                        const agx_check *check) {
  uint32_t i, j;
  int order;
  uint64_t length;
  switch (check->kind) {
    case AGX_CHECK_MIN:
      order = against(type, value, check->text);
      return order == 0 || order == 1 || refused(walk, AGX_VALUE, "the value is below its bound");
    case AGX_CHECK_MAX:
      return against(type, value, check->text) <= 0 ||
             refused(walk, AGX_VALUE, "the value is above its bound");
    case AGX_CHECK_EXCLUSIVE_MIN:
      return against(type, value, check->text) == 1 ||
             refused(walk, AGX_VALUE, "the value is not above its bound");
    case AGX_CHECK_EXCLUSIVE_MAX:
      return against(type, value, check->text) < 0 ||
             refused(walk, AGX_VALUE, "the value is not below its bound");
    case AGX_CHECK_MIN_LENGTH:
    case AGX_CHECK_MAX_LENGTH:
      length = type->kind == AGX_KIND_BYTES ? count_of(value)
                                            : code_points(text_of(value), count_of(value));
      if (check->kind == AGX_CHECK_MIN_LENGTH)
        return length >= check->length || refused(walk, AGX_VALUE, "the value is too short");
      return length <= check->length || refused(walk, AGX_VALUE, "the value is too long");
    case AGX_CHECK_PATTERN:
      return agx_match(check->program, (size_t)check->length, text_of(value), count_of(value)) ||
             refused(walk, AGX_VALUE, "the value does not match its pattern");
    case AGX_CHECK_PROVED:
      return check->proved(text_of(value), count_of(value)) ||
             refused(walk, AGX_VALUE, "the value does not match its pattern");
    case AGX_CHECK_ENUM:
      return among(type, value, check) || refused(walk, AGX_VALUE, "the value is not enumerated");
    case AGX_CHECK_NOT_ENUM:
      return !among(type, value, check) || refused(walk, AGX_VALUE, "the value is excluded");
    case AGX_CHECK_NONEMPTY:
      return count_of(value) > 0 || refused(walk, AGX_VALUE, "the value is empty");
    case AGX_CHECK_UNIQUE:
      for (i = 0; i < count_of(value); i++)
        for (j = i + 1; j < count_of(value); j++)
          if (equal(type->item, AGX_AT(value, type->items + i * type->stride),
                    AGX_AT(value, type->items + j * type->stride), walk->pools))
            return refused(walk, AGX_VALUE, "two items are equal");
      return true;
  }
  return false;
}

static bool member_present(const agx_field *field, const void *record) {
  return !field->has_presence ||
         *(const agx_presence *)AGX_AT(record, field->presence) == AGX_PRESENT;
}

/* An element of a member and one of the member it is a subset of. Their type is
   one, and each member's bounds say whether an integer of it is an int64_t or
   decimal text. */
static bool same_element(const agx_type *left, const void *a, const agx_type *right, const void *b,
                         const char *pools) {
  char digits[24];
  int size;
  if (left->kind == right->kind) return equal(left, a, b, pools);
  if (right->kind == AGX_KIND_INT64) return same_element(right, b, left, a, pools);
  size = snprintf(digits, sizeof digits, "%lld", (long long)*(const int64_t *)a);
  return agx_int_cmp(digits, (size_t)size, text_of(b), count_of(b)) == 0;
}

/* Every element of the part is an element of the whole; an absent whole has none. */
static bool subset_holds(const agx_type *type, const void *record, const agx_subset *subset,
                         const char *pools) {
  const agx_field *part = &type->fields[subset->part], *whole = &type->fields[subset->whole];
  const char *left = AGX_AT(record, part->offset), *right = AGX_AT(record, whole->offset);
  bool many = part->type->kind == AGX_KIND_SEQUENCE, wide = whole->type->kind == AGX_KIND_SEQUENCE;
  const agx_type *item = many ? part->type->item : part->type;
  const agx_type *other = wide ? whole->type->item : whole->type;
  uint32_t i, j, count, candidates;
  if (!member_present(part, record)) return true;
  count = many ? count_of(left) : 1;
  candidates = !member_present(whole, record) ? 0 : wide ? count_of(right) : 1;
  for (i = 0; i < count; i++) {
    bool found = false;
    for (j = 0; j < candidates && !found; j++)
      found = same_element(item, many ? left + part->type->items + i * part->type->stride : left,
                           other,
                           wide ? right + whole->type->items + j * whole->type->stride : right, pools);
    if (!found) return false;
  }
  return true;
}

static bool valid(walker *walk, const agx_type *type, const void *value) {
  size_t f, mark;
  uint32_t i, j;
  switch (type->kind) {
    case AGX_KIND_BOOL:
    case AGX_KIND_INT64: break;
    case AGX_KIND_FLOAT32:
      if (!(*(const float *)value >= -FLT_MAX && *(const float *)value <= FLT_MAX))
        return refused(walk, AGX_VALUE, "the number is not finite");
      break;
    case AGX_KIND_FLOAT64:
      if (!(*(const double *)value >= -DBL_MAX && *(const double *)value <= DBL_MAX))
        return refused(walk, AGX_VALUE, "the number is not finite");
      break;
    case AGX_KIND_ENUM:
      if (*(const int32_t *)value < 0 || (size_t)*(const int32_t *)value >= type->name_count)
        return refused(walk, AGX_TYPE, "the value is no variant");
      break;
    case AGX_KIND_TEXT:
      if (count_of(value) > type->capacity) return over(walk, type, "the text is longer than its bound");
      if (code_points(text_of(value), count_of(value)) == SIZE_MAX)
        return refused(walk, AGX_TYPE, "the text is not UTF-8");
      if (!form_holds(type, text_of(value), count_of(value)))
        return refused(walk, AGX_VALUE, "the text has another form than its type");
      break;
    case AGX_KIND_BYTES:
      if (count_of(value) > type->capacity) return over(walk, type, "the bytes are more than their bound");
      break;
    case AGX_KIND_RAW:
      if (count_of(value) > type->capacity) return over(walk, type, "the JSON is longer than its bound");
      if (!raw_holds(walk, value)) return false;
      break;
    case AGX_KIND_RECORD:
      if (!descend(walk)) return false;
      for (f = 0; f < type->field_count; f++) {
        const agx_field *field = &type->fields[f];
        mark = path_name(walk->error, field->name, strlen(field->name));
        if (field->has_presence) {
          agx_presence presence = *(const agx_presence *)AGX_AT(value, field->presence);
          if (presence != AGX_PRESENT && !(presence == AGX_NULL && field->nullable) &&
              !(presence == AGX_ABSENT && field->optional))
            return refused(walk, AGX_TYPE, "the member may not have this presence");
        }
        if (member_present(field, value) && !valid(walk, field->type, AGX_AT(value, field->offset)))
          return false;
        walk->error->path[mark] = '\0';
      }
      if (type->extra != NULL && !extra_holds(walk, type, AGX_AT(value, type->extra_offset)))
        return false;
      for (f = 0; f < type->subset_count; f++)
        if (!subset_holds(type, value, &type->subsets[f], walk->pools))
          return fail(walk->error, AGX_VALUE, AGX_SUBSET_VIOLATION,
                      "an element is not one of the member it is a subset of", 0);
      walk->depth++;
      break;
    case AGX_KIND_UNION: {
      int32_t kind = *(const int32_t *)value;
      const agx_variant *variant;
      const char *payload = AGX_AT(value, type->items);
      if (kind < 0 || (size_t)kind >= type->variant_count)
        return refused(walk, AGX_TYPE, "the value is no variant");
      variant = &type->variants[kind];
      if (variant->name == NULL) {
        agx_error inner;
        reader in;
        size_t found = 0;
        if (!valid(walk, variant->payload, payload)) return false;
        if (type->bare) {
          for (f = 0; f + 1 < type->variant_count; f++)
            if (named(type->variants[f].name, text_of(payload), count_of(payload)))
              return refused(walk, AGX_TYPE, "an unknown variant has the name of a known one");
          break;
        }
        begin(&inner);
        in = reader_of(text_of(payload), count_of(payload), &inner);
        if (!eat(&in, '{')) return refused(walk, AGX_TYPE, "an unknown variant is an object");
        while (peek(&in) == '"') {
          static const char *const parts[] = {"kind", "value"};
          size_t part;
          if (!name_among(&in, parts, sizeof parts[0], 2, &part) || part == 2 || !eat(&in, ':'))
            return refused(walk, AGX_TYPE, "an unknown variant has the members kind and value");
          if (part == 0) {
            if (!name_among(&in, &type->variants[0].name, sizeof *type->variants,
                            type->variant_count - 1, &f) || f + 1 != type->variant_count)
              return refused(walk, AGX_TYPE, "an unknown variant has the name of a known one");
            found = 1;
          } else {
            (void)skip(&in);
          }
          (void)eat(&in, ',');
        }
        if (found == 0) return refused(walk, AGX_TYPE, "a variant has no kind");
      } else if (variant->payload != NULL) {
        if (!descend(walk)) return false;
        mark = path_name(walk->error, "value", 5);
        if (!valid(walk, variant->payload, payload)) return false;
        walk->error->path[mark] = '\0';
        walk->depth++;
      }
      break;
    }
    case AGX_KIND_SEQUENCE:
    case AGX_KIND_MAP:
      if (count_of(value) > type->capacity) return over(walk, type, "the items are more than their bound");
      if (count_of(value) < type->lower) return refused(walk, AGX_VALUE, "the items are too few");
      if (!descend(walk)) return false;
      for (i = 0; i < count_of(value); i++) {
        const char *item = AGX_AT(value, type->items + i * type->stride);
        if (type->kind == AGX_KIND_MAP) {
          mark = strlen(walk->error->path);
          if (!valid(walk, type->key, item)) return false;
          for (j = 0; j < i; j++)
            if (equal(type->key, AGX_AT(value, type->items + j * type->stride), item, walk->pools))
              return refused(walk, AGX_TYPE, "a member is repeated");
          (void)path_name(walk->error, text_of(item), count_of(item));
          item += type->value;
        } else {
          mark = path_index(walk->error, i);
        }
        if (!valid(walk, type->item, item)) return false;
        walk->error->path[mark] = '\0';
      }
      walk->depth++;
      break;
    case AGX_KIND_NODE: {
      uint32_t index = *(const uint32_t *)value;
      if (walk->pools == NULL || index >= type->capacity ||
          index >= *(const uint32_t *)AGX_AT(walk->pools, type->pool_used))
        return refused(walk, AGX_TYPE, "the index names no node of its pool");
      if (!valid(walk, type->item, walk->pools + type->pool_nodes + index * type->item->size))
        return false;
      break;
    }
  }
  for (f = 0; f < type->check_count; f++)
    if (!check_holds(walk, type, value, &type->checks[f])) return false;
  return true;
}

bool agx_validate(const agx_type *type, const void *value, const void *pools, uint32_t depth,
                  agx_error *error) {
  walker walk;
  walk.pools = (const char *)pools;
  walk.error = error;
  walk.depth = depth;
  begin(error);
  return valid(&walk, type, value);
}

/* ---- reading a value ---- */

static bool full(reader *in, const agx_type *type, const char *reason) {
  return refuse(in, type->exact ? AGX_VALUE : AGX_CAPACITY, reason);
}

static void close_text(void *value, uint32_t length) {
  *(uint32_t *)value = length;
  AGX_IN(value, sizeof(uint32_t))[length] = '\0';
}

static int base64_value(char byte) {
  const char *found = byte == '\0' ? NULL : strchr(base64_digits, byte);
  return found == NULL ? -1 : (int)(found - base64_digits);
}

static bool read_bytes(reader *in, const agx_type *type, void *value) {
  uint8_t *out = (uint8_t *)AGX_IN(value, sizeof(uint32_t));
  char byte[4];
  size_t size, digits = 0, pads = 0;
  uint32_t bits = 0, length = 0;
  bool beyond = false;
  if (!open_string(in)) return false;
  for (;;) {
    int digit_value;
    if (!character(in, byte, &size)) return false;
    if (size == 0) break;
    digit_value = size == 1 ? base64_value(byte[0]) : -1;
    if (size == 1 && byte[0] == '=' && digits % 4 >= 2) {
      pads++;
    } else if (digit_value < 0 || pads > 0) {
      return refuse(in, AGX_TYPE, "the string is not base64");
    } else {
      bits = (bits << 6) | (uint32_t)digit_value;
      if (digits++ % 4 != 0) {
        uint32_t left = (uint32_t)(6 - 2 * ((digits - 1) % 4));
        if (length < type->capacity) out[length++] = (uint8_t)(bits >> left);
        else beyond = true;
        bits &= (1u << left) - 1u;
      }
    }
  }
  if ((digits + pads) % 4 != 0 || pads > 2 || bits != 0)
    return refuse(in, AGX_TYPE, "the string is not base64");
  if (beyond) return full(in, type, "the bytes are more than their bound");
  *(uint32_t *)value = length;
  return true;
}

static bool copy_raw(reader *in, const agx_type *type, void *value) {
  size_t start;
  (void)peek(in);
  start = in->at;
  if (!skip(in)) return false;
  if (in->at - start > type->capacity) return full(in, type, "the JSON is longer than its bound");
  memcpy(AGX_IN(value, sizeof(uint32_t)), in->json + start, in->at - start);
  close_text(value, (uint32_t)(in->at - start));
  return true;
}

/* Takes the member of the unknown members that `name` names out of them. */
static void drop_unknown(const reader *name, void *value) {
  char *data = AGX_IN(value, sizeof(uint32_t));
  uint32_t used = count_of(value);
  agx_error ignored;
  reader in;
  if (used == 0) return;
  begin(&ignored);
  in = reader_of(data, used, &ignored);
  (void)eat(&in, '{');
  while (peek(&in) == '"') {
    size_t from = in.at, to;
    bool found = same_string(in, *name);
    if (!skip(&in) || !eat(&in, ':') || !skip(&in)) return;
    to = in.at;
    if (found) {
      /* Its comma goes with it: the one after, or the one before. */
      if (data[to] == ',') to++;
      else if (data[from - 1] == ',') from--;
      memmove(data + from, data + to, used - to);
      used -= (uint32_t)(to - from);
      close_text(value, used == 2 ? 0 : used);
      return;
    }
    (void)eat(&in, ',');
  }
}

/* Adds the member whose name starts at `start` to the unknown members. */
static bool add_unknown(reader *in, const agx_type *type, void *value, size_t start) {
  uint32_t used;
  size_t size = in->at - start;
  char *data = AGX_IN(value, sizeof(uint32_t));
  reader name = *in;
  name.at = start;
  drop_unknown(&name, value);
  used = count_of(value);
  if (size + 2 > type->capacity || used > type->capacity - (used == 0 ? size + 2 : size + 1))
    return full(in, type, "the unknown members are longer than the raw JSON bound");
  data[used == 0 ? 0 : used - 1] = used == 0 ? '{' : ',';
  if (used == 0) used = 1;
  memcpy(data + used, in->json + start, size);
  used += (uint32_t)size;
  data[used++] = '}';
  close_text(value, used);
  return true;
}

static bool read_value(reader *in, const agx_type *type, void *value);

static bool read_text(reader *in, const agx_type *type, void *value) {
  char *data = AGX_IN(value, sizeof(uint32_t));
  size_t length, i;
  bool beyond;
  decimal parts;
  if (!string(in, data, type->capacity, &length, &beyond)) return false;
  if (beyond) return full(in, type, "the text is longer than its bound");
  if (type->form == AGX_TEXT_DECIMAL && type->scale > 0 && decimal_parts(data, length, &parts) &&
      parts.fraction_length < type->scale) {
    size_t zeros = type->scale - parts.fraction_length, point = parts.fraction_length == 0;
    if (type->capacity - length < zeros + point)
      return full(in, type, "the text is longer than its bound");
    if (point) data[length++] = '.';
    for (i = 0; i < zeros; i++) data[length++] = '0';
  }
  close_text(value, (uint32_t)length);
  return true;
}

static bool read_member(reader *in, const agx_field *field, void *record) {
  if (field->nullable && word(in, "null")) {
    *(agx_presence *)AGX_IN(record, field->presence) = AGX_NULL;
    return true;
  }
  if (field->has_presence) *(agx_presence *)AGX_IN(record, field->presence) = AGX_PRESENT;
  return read_value(in, field->type, AGX_IN(record, field->offset));
}

static bool read_record(reader *in, const agx_type *type, void *value) {
  uint32_t seen[(AGX_FIELDS_MAX + 31) / 32];
  size_t i;
  memset(seen, 0, sizeof seen);
  if (type->extra != NULL) close_text(AGX_IN(value, type->extra_offset), 0);
  if (!eat(in, '{')) return refuse(in, AGX_TYPE, "an object is expected");
  if (!deeper(in)) return false;
  if (!eat(in, '}')) {
    do {
      size_t start, mark;
      if (peek(in) != '"') return refuse(in, AGX_SYNTAX, "a member name is expected");
      start = in->at;
      if (!name_among(in, field_names(type), sizeof *type->fields, type->field_count, &i))
        return false;
      if (!eat(in, ':')) return refuse(in, AGX_SYNTAX, "a colon is expected");
      if (i == type->field_count) {
        if (type->extra == NULL) return refuse(in, AGX_TYPE, "a member is unknown");
        if (!skip(in) || !add_unknown(in, type->extra, AGX_IN(value, type->extra_offset), start))
          return false;
        continue;
      }
      if ((seen[i / 32] >> (i % 32)) & 1u) return refuse(in, AGX_TYPE, "a member is repeated");
      seen[i / 32] |= (uint32_t)1 << (i % 32);
      mark = path_name(in->error, type->fields[i].name, strlen(type->fields[i].name));
      if (!read_member(in, &type->fields[i], value)) return false;
      in->error->path[mark] = '\0';
    } while (eat(in, ','));
    if (!eat(in, '}')) return refuse(in, AGX_SYNTAX, "a comma or the end is expected");
  }
  for (i = 0; i < type->field_count; i++) {
    const agx_field *field = &type->fields[i];
    size_t mark;
    if ((seen[i / 32] >> (i % 32)) & 1u) continue;
    mark = path_name(in->error, field->name, strlen(field->name));
    if (field->default_json != NULL) {
      reader inner = reader_of(field->default_json, strlen(field->default_json), in->error);
      inner.depth = in->depth;
      inner.pools = in->pools;
      if (!read_member(&inner, field, value)) return false;
    } else if (field->optional) {
      *(agx_presence *)AGX_IN(value, field->presence) = AGX_ABSENT;
    } else {
      return refuse(in, AGX_TYPE, "a member is missing");
    }
    in->error->path[mark] = '\0';
  }
  in->depth++;
  return true;
}

static bool read_union(reader *in, const agx_type *type, void *value) {
  static const char *const parts[] = {"kind", "value"};
  bool open = type->variants[type->variant_count - 1].name == NULL;
  size_t known = type->variant_count - open, start, end, kind_at = 0, value_at = 0, part, found, mark;
  void *payload = AGX_IN(value, type->items);
  (void)peek(in);
  start = in->at;
  if (type->bare) {
    if (!name_among(in, &type->variants[0].name, sizeof *type->variants, known, &found)) return false;
    *(int32_t *)value = (int32_t)found;
    if (found < known) return true;
    in->at = start;
    return read_value(in, type->variants[found].payload, payload);
  }
  if (!eat(in, '{')) return refuse(in, AGX_TYPE, "an object is expected");
  if (!deeper(in)) return false;
  if (!eat(in, '}')) {
    do {
      if (peek(in) != '"') return refuse(in, AGX_SYNTAX, "a member name is expected");
      if (!name_among(in, parts, sizeof parts[0], 2, &part)) return false;
      if (part == 2) return refuse(in, AGX_TYPE, "a member is unknown");
      if (!eat(in, ':')) return refuse(in, AGX_SYNTAX, "a colon is expected");
      if ((part == 0 ? kind_at : value_at) != 0) return refuse(in, AGX_TYPE, "a member is repeated");
      *(part == 0 ? &kind_at : &value_at) = in->at;
      if (!skip(in)) return false;
    } while (eat(in, ','));
    if (!eat(in, '}')) return refuse(in, AGX_SYNTAX, "a comma or the end is expected");
  }
  end = in->at;
  if (kind_at == 0) return refuse(in, AGX_TYPE, "a variant has no kind");
  in->at = kind_at;
  if (!name_among(in, &type->variants[0].name, sizeof *type->variants, known, &found)) return false;
  if (found == known && !open) return refuse(in, AGX_TYPE, "the value is no variant");
  *(int32_t *)value = (int32_t)found;
  if (found == known) {
    in->depth++;
    in->at = start;
    return copy_raw(in, type->variants[found].payload, payload);
  }
  if ((type->variants[found].payload != NULL) != (value_at != 0))
    return refuse(in, AGX_TYPE, "a variant has a value exactly where it declares one");
  if (value_at != 0) {
    in->at = value_at;
    mark = path_name(in->error, "value", 5);
    if (!read_value(in, type->variants[found].payload, payload)) return false;
    in->error->path[mark] = '\0';
  }
  in->at = end;
  in->depth++;
  return true;
}

static bool read_items(reader *in, const agx_type *type, void *value) {
  bool map = type->kind == AGX_KIND_MAP;
  char close = map ? '}' : ']';
  uint32_t count = 0;
  if (!eat(in, map ? '{' : '['))
    return refuse(in, AGX_TYPE, map ? "an object is expected" : "an array is expected");
  if (!deeper(in)) return false;
  if (!eat(in, close)) {
    do {
      char *item = AGX_IN(value, type->items + count * type->stride);
      size_t mark;
      if (count == type->capacity) return full(in, type, "the items are more than their bound");
      if (map) {
        if (peek(in) != '"') return refuse(in, AGX_SYNTAX, "a member name is expected");
        if (!read_value(in, type->key, item)) return false;
        if (!eat(in, ':')) return refuse(in, AGX_SYNTAX, "a colon is expected");
        mark = path_name(in->error, text_of(item), count_of(item));
        item += type->value;
      } else {
        mark = path_index(in->error, count);
      }
      if (!read_value(in, type->item, item)) return false;
      in->error->path[mark] = '\0';
      count++;
    } while (eat(in, ','));
    if (!eat(in, close)) return refuse(in, AGX_SYNTAX, "a comma or the end is expected");
  }
  *(uint32_t *)value = count;
  in->depth++;
  return true;
}

static bool read_value(reader *in, const agx_type *type, void *value) {
  const char *text;
  size_t length, start;
  bool integer, beyond;
  double wide;
  switch (type->kind) {
    case AGX_KIND_BOOL:
      if (word(in, "true")) *(bool *)value = true;
      else if (word(in, "false")) *(bool *)value = false;
      else return refuse(in, AGX_TYPE, "a boolean is expected");
      return true;
    case AGX_KIND_INT64:
      if (type->wire_text) {
        char digits[24];
        if (!string(in, digits, sizeof digits, &length, &beyond)) return false;
        if (beyond || !to_int64(digits, length, (int64_t *)value))
          return refuse(in, AGX_TYPE, "an integer of 64 bits in decimal digits is expected");
        return true;
      }
      if (!number(in, &text, &length, &integer)) return false;
      return (integer && to_int64(text, length, (int64_t *)value)) ||
             refuse(in, AGX_TYPE, "an integer of 64 bits is expected");
    case AGX_KIND_FLOAT32:
    case AGX_KIND_FLOAT64:
      if (!number(in, &text, &length, &integer)) return false;
      if (length > AGX_NUMBER_MAX)
        return refuse(in, AGX_CAPACITY, "the number is longer than the reader takes");
      if (!to_double(text, length, &wide) || wide > DBL_MAX || wide < -DBL_MAX ||
          /* From half a step past FLT_MAX a float rounds to infinity. */
          (type->kind == AGX_KIND_FLOAT32 && (wide >= 0x1.ffffffp127 || wide <= -0x1.ffffffp127)))
        return refuse(in, AGX_VALUE, "the number is not finite");
      if (type->kind == AGX_KIND_FLOAT32)
        *(float *)value = wide > FLT_MAX ? FLT_MAX : wide < -FLT_MAX ? -FLT_MAX : (float)wide;
      else *(double *)value = wide;
      return true;
    case AGX_KIND_ENUM:
      if (!name_among(in, type->names, sizeof type->names[0], type->name_count, &length)) return false;
      if (length == type->name_count) return refuse(in, AGX_TYPE, "the value is no variant");
      *(int32_t *)value = (int32_t)length;
      return true;
    case AGX_KIND_TEXT: return read_text(in, type, value);
    case AGX_KIND_BYTES: return read_bytes(in, type, value);
    case AGX_KIND_RAW: return copy_raw(in, type, value);
    case AGX_KIND_RECORD: return read_record(in, type, value);
    case AGX_KIND_UNION: return read_union(in, type, value);
    case AGX_KIND_SEQUENCE:
    case AGX_KIND_MAP: return read_items(in, type, value);
    case AGX_KIND_NODE: {
      uint32_t *used, index;
      if (in->pools == NULL) return refuse(in, AGX_CAPACITY, "there is no pool for the node");
      used = (uint32_t *)AGX_IN(in->pools, type->pool_used);
      start = in->at;
      if (*used >= type->capacity) {
        in->at = start;
        return refuse(in, AGX_CAPACITY, "the nodes are more than their pool holds");
      }
      index = (*used)++;
      *(uint32_t *)value = index;
      return read_value(in, type->item, in->pools + type->pool_nodes + index * type->item->size);
    }
  }
  return false;
}

bool agx_decode(const agx_type *type, const char *json, size_t length, uint32_t depth,
                void *value, void *pools, agx_error *error) {
  reader in;
  begin(error);
  in = reader_of(json, length, error);
  in.depth = depth;
  in.pools = (char *)pools;
  if (!read_value(&in, type, value)) return false;
  space(&in);
  if (in.at != in.length) return refuse(&in, AGX_SYNTAX, "text follows the JSON value");
  return agx_validate(type, value, pools, depth, error);
}

/* ---- writing a value ---- */

static bool put(writer *out, const char *text, size_t length) {
  if (out->capacity - out->length <= length) /* keeps a byte for the NUL */
    return fail(out->error, AGX_CAPACITY, NULL, "the buffer is too small", 0);
  memcpy(out->buffer + out->length, text, length);
  out->length += length;
  return true;
}

static bool put_string(writer *out, const char *text, size_t length) {
  size_t i, from = 0;
  if (!put(out, "\"", 1)) return false;
  for (i = 0; i < length; i++) {
    unsigned char byte = (unsigned char)text[i];
    char escape[8];
    int size;
    if (byte >= 0x20 && byte != '"' && byte != '\\') continue;
    size = byte < 0x20 ? snprintf(escape, sizeof escape, "\\u%04x", (unsigned)byte)
                       : snprintf(escape, sizeof escape, "\\%c", byte);
    if (!put(out, text + from, i - from) || !put(out, escape, (size_t)size)) return false;
    from = i + 1;
  }
  return put(out, text + from, length - from) && put(out, "\"", 1);
}

static bool put_name(writer *out, const char *text, size_t length, bool *first) {
  bool comma = !*first;
  *first = false;
  return (!comma || put(out, ",", 1)) && put_string(out, text, length) && put(out, ":", 1);
}

/* The shortest digits that read back as the same number. */
static bool put_float(writer *out, double value, bool narrow) {
  char text[48];
  const char *point = localeconv()->decimal_point;
  size_t width = strlen(point);
  int digits;
  char *found;
  if (value == 0) return put(out, "0", 1);
  for (digits = 1; digits < 17; digits++) {
    double back;
    (void)snprintf(text, sizeof text, "%.*g", digits, value);
    back = strtod(text, NULL);
    if (narrow ? (float)back == (float)value : back == value) break;
  }
  (void)snprintf(text, sizeof text, "%.*g", digits, value);
  found = strstr(text, point);
  if (found != NULL && width > 0) {
    *found = '.';
    memmove(found + 1, found + width, strlen(found + width) + 1);
  }
  return put(out, text, strlen(text));
}

static bool write_value(writer *out, const agx_type *type, const void *value) {
  uint32_t i;
  size_t f;
  bool first = true;
  switch (type->kind) {
    case AGX_KIND_BOOL:
      return *(const bool *)value ? put(out, "true", 4) : put(out, "false", 5);
    case AGX_KIND_INT64: {
      char digits[24];
      int size = snprintf(digits, sizeof digits, "%lld", (long long)*(const int64_t *)value);
      return type->wire_text ? put_string(out, digits, (size_t)size) : put(out, digits, (size_t)size);
    }
    case AGX_KIND_FLOAT32: return put_float(out, (double)*(const float *)value, true);
    case AGX_KIND_FLOAT64: return put_float(out, *(const double *)value, false);
    case AGX_KIND_ENUM: {
      const char *name = type->names[*(const int32_t *)value];
      return put_string(out, name, strlen(name));
    }
    case AGX_KIND_TEXT: return put_string(out, text_of(value), count_of(value));
    case AGX_KIND_RAW: return put(out, text_of(value), count_of(value));
    case AGX_KIND_BYTES: {
      const uint8_t *octets = (const uint8_t *)text_of(value);
      uint32_t count = count_of(value);
      char group[4];
      if (!put(out, "\"", 1)) return false;
      for (i = 0; i < count; i += 3) {
        base64_group(octets + i, count - i < 3 ? count - i : 3, group);
        if (!put(out, group, 4)) return false;
      }
      return put(out, "\"", 1);
    }
    case AGX_KIND_RECORD:
      if (!put(out, "{", 1)) return false;
      for (f = 0; f < type->field_count; f++) {
        const agx_field *field = &type->fields[f];
        bool present = member_present(field, value);
        if (!present && *(const agx_presence *)AGX_AT(value, field->presence) == AGX_ABSENT) continue;
        if (!put_name(out, field->name, strlen(field->name), &first)) return false;
        if (!(present ? write_value(out, field->type, AGX_AT(value, field->offset))
                      : put(out, "null", 4)))
          return false;
      }
      if (type->extra != NULL) {
        /* An object: its members follow, without its braces. */
        const char *extra = AGX_AT(value, type->extra_offset);
        const char *open = memchr(text_of(extra), '{', count_of(extra));
        size_t length = open == NULL ? 0 : count_of(extra) - (size_t)(open - text_of(extra));
        while (length > 0 && open[length - 1] != '}') length--;
        if (length > 2 && strcspn(open, "\"") < length &&
            !((first || put(out, ",", 1)) && put(out, open + 1, length - 2)))
          return false;
      }
      return put(out, "}", 1);
    case AGX_KIND_UNION: {
      const agx_variant *variant = &type->variants[*(const int32_t *)value];
      const char *payload = AGX_AT(value, type->items);
      if (variant->name == NULL) return write_value(out, variant->payload, payload);
      if (type->bare) return put_string(out, variant->name, strlen(variant->name));
      if (!put(out, "{", 1) || !put_name(out, "kind", 4, &first) ||
          !put_string(out, variant->name, strlen(variant->name)))
        return false;
      if (variant->payload != NULL && !(put_name(out, "value", 5, &first) &&
                                        write_value(out, variant->payload, payload)))
        return false;
      return put(out, "}", 1);
    }
    case AGX_KIND_SEQUENCE:
    case AGX_KIND_MAP:
      if (!put(out, type->kind == AGX_KIND_MAP ? "{" : "[", 1)) return false;
      for (i = 0; i < count_of(value); i++) {
        const char *item = AGX_AT(value, type->items + i * type->stride);
        if (type->kind == AGX_KIND_MAP) {
          if (!put_name(out, text_of(item), count_of(item), &first)) return false;
          item += type->value;
        } else if (i > 0 && !put(out, ",", 1)) {
          return false;
        }
        if (!write_value(out, type->item, item)) return false;
      }
      return put(out, type->kind == AGX_KIND_MAP ? "}" : "]", 1);
    case AGX_KIND_NODE:
      return write_value(out, type->item,
                         out->pools + type->pool_nodes + *(const uint32_t *)value * type->item->size);
  }
  return false;
}

bool agx_encode(const agx_type *type, const void *value, const void *pools, uint32_t depth,
                char *buffer, size_t capacity, size_t *written, agx_error *error) {
  writer out;
  *written = 0;
  if (!agx_validate(type, value, pools, depth, error)) return false;
  out.buffer = buffer;
  out.capacity = capacity;
  out.length = 0;
  out.pools = (const char *)pools;
  out.error = error;
  if (!write_value(&out, type, value)) return false;
  buffer[out.length] = '\0';
  *written = out.length;
  return true;
}

/* ---- extensions ---- */

static bool listed(const char *name, const char *const *names, size_t count) {
  size_t i;
  for (i = 0; i < count; i++)
    if (strcmp(names[i], name) == 0) return true;
  return false;
}

bool agx_extension_decide(const char *identity, bool required, const char *capability,
                          const char *const *declared, size_t declared_count,
                          const char *const *admitted, size_t admitted_count, agx_error *error) {
  begin(error);
  if (!required) return true;
  if (capability != NULL && !listed(capability, admitted, admitted_count))
    return fail(error, AGX_VALUE, AGX_UNKNOWN_REQUIRED_EXTENSION,
                "the extension requires a capability that is not admitted", 0);
  return listed(identity, declared, declared_count) ||
         fail(error, AGX_VALUE, AGX_UNKNOWN_REQUIRED_EXTENSION,
              "the required extension is not declared", 0);
}
