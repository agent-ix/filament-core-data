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
  size_t path;
} reader;

typedef struct {
  char *buffer;
  size_t capacity, length;
  uint32_t depth;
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
  if (order != 0) return order;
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
    case AGX_TEXT_DATE: return date_instant(text, length, &when);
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
      return order != 0 ? order : left_length < right_length ? -1 : left_length > right_length;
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
