# strip-check 0.1 specification

Source: Gettysburg Stage 4 authoring rules R1–R10 and Stage 5 item 16
(typed script, strip test, override log), generalised.

## 1. Lines

`Line { n, verb, text, fields, actor, body }`; `body` is ORDER `{at, source,
input}`, OUTCOME `{window, check}`, GLOSS `{returns, owner}` or Untyped.
`fields` names every field the line carries (nested check fields
included), used by the forcing and arrival rules; `text` is never state.

## 2. Validation (`validate(lines, policy)`), per line, in order

- `DUP`: the number was used before.
- `R1`: untyped (no further checks on that line).
- `R3`: a field in `forcing_fields`.
- `R10`: the text contains a `banned_phrases` entry (case-insensitive).
- ORDER: `R2` if the verb is a result verb, else if it is not an order verb;
  `R2` if the source is empty; `TIME` if `at` is missing; `R5` if the text
  mentions an arrival word or a field starts with `arrival_field_prefix`;
  `REQ` for each required field of the verb that is missing; `R4` if a scope
  is set, the verb is a scope verb and the actor is not in scope.
- OUTCOME: `VERB` if the verb is not an outcome verb; `WINDOW` if the
  window has `hi ≤ lo`; `R5` if there is no window and the text mentions an
  arrival word or a field is an `arrival_markers` entry.
- GLOSS: `R9` if `returns` or `owner` is empty; `R9` if it has a verb.

Arrival words: lower-cased word sequences; a trailing `*` matches a prefix
of the last word. Counts are `[ORDER, OUTCOME, GLOSS]`. `verdict()` is
ACCEPT or REFUSE-MALFORMED.

## 3. Strip test

`inputs(lines)` = `(at, input)` of ORDER lines with `at ≥ 0`, in script
order. `strip_test(lines, run, holds)` runs `run(lines)` and
`run(strip_outcomes(lines))`, compares their checkpoint logs with
`tick_tape::compare`, and evaluates `holds(world, line)` for every OUTCOME
on both final worlds. `compared_after_start` counts checkpoints in both
logs at a tick after 0 (tick 0 is the shared starting world).
`verdict()`: REFUSE-UNCERTIFIED-CLAIM if a common checkpoint differs, if
either log has a checkpoint the other lacks (`uncompared > 0`: the runs
reached different ticks), or if the hit lists differ; else COULD-NOT-LOOK if
`compared_after_start = 0` (nothing the lines did was compared); else
ACCEPT. `pass()` is `verdict()` = ACCEPT.

## 4. Override log (`overrides::check`)

Problems: an entry not written by `referee`; an entry without a source; an
`(id, param)` logged twice; an instance whose class has no defaults; a
parameter with no class default; a parameter off its default with no entry,
or whose entry's value or default does not match; an entry for a parameter
equal to its default; an entry naming no instance parameter.
`override_count` = parameters off their class default.
