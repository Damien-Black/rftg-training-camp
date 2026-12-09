# C → Rust porting conventions (engine & AI)

The port is **faithful first**: same function names, same control flow, same
iteration order, same RNG calls, same integer semantics. Parity tests compare
the Rust engine bit-for-bit against the original C, so do not "improve" logic
while porting. Idiomatic cleanups come later, behind the parity tests.

## Types

| C | Rust |
|---|---|
| `game *g` | `g: &mut Game` (always `&mut`) |
| `g->p[who].control->...` / `message_add*` | `ctl: &mut dyn Control` parameter (2nd arg). Only functions that (transitively) ask players or emit messages take `ctl`; see the signature list |
| `int` scalar | `i32` |
| `int list[]` / `int special[]` | `&mut [i32]` (callers allocate `[0i32; ND]`, `ND == MAX_DECK`) |
| `int *nl, int *ns` for choices | `Option<&mut i32>` (`NULL` → `None`); C `NULL` list → `&mut []` |
| other `int *out` | `&mut i32` |
| `design *d_ptr` param | `d: usize` design index |
| `card *c_ptr` param | card index `i32` (`NULL` → `-1`) |
| `power *o_ptr` | `&Power` (copy it out first if you need `g` mutably: `let o = *o_ptr;`) |
| `power_where w_list[]` | `[PowerWhere; MAX_POWER_WHERE]` from `power_buf()`; `.o` is the `Power` (copy) |
| `vp_bonus *` | `&VpBonus` |
| `char *reason` | `Option<&str>` |
| `double` | `f64` |

Field renames: `card.where` → `where_`, `design.type` → `type_`, `vp_bonus.type`
→ `type_`, `c_ptr->d_ptr->X` → `g.deck[i].d().X` or `g.d(i).X`,
`d_ptr->num_power` → `d.powers.len()`, `d_ptr->num_vp_bonus` → `d.bonuses.len()`,
`p_ptr->name` → `g.name(who)`, `g->camp` → `g.camp` / `g.campaign()`,
`exp_info[g->expanded]` → `exp_info(g)`, design comparisons
`c->d_ptr == d_ptr` → `c.d == d` (`u16` index), `&library[i]` → index `i`,
`num_design` → `num_design()`.

Card flags are `u32` (`FLAG_*`), power codes are `u64` (`P1_*`…`P5_*`),
everything else (`MISC_*`, `CHOICE_*`, `WHERE_*`, `GOAL_*` …) is `i32`.
`g.deck[x as usize]`, `g.p[who as usize]` — indices are stored as `i32`
because `-1` is a sentinel.

## Pointer aliasing

C freely holds `player *p_ptr` / `card *c_ptr` while calling functions that
mutate `g`. In Rust: re-index (`g.p[w].field`) after any call that takes `g`,
or copy small structs out (`let c = g.deck[i];` — `Card`/`Player`/`Power` are
`Copy`). Be careful that a copy doesn't hide a mutation the C code would have
observed through the pointer.

## Messages

Wrap message formatting in `if g.simulation == 0 { ... }` exactly where the C
does (formatting costs time in simulations). `sprintf(msg, ...)` →
`format!`, `message_add(g, msg)` → `message_add(g, ctl, &msg)`,
`message_add_formatted(g, msg, TAG)` → `message_add_formatted(g, ctl, &msg, TAG)`.
`g->p[who].control->private_message` (pointer test) → `ctl.has_private_message(who)`,
the call → `ctl.private_message(g, who, &msg, TAG)`.
`p_ptr->control->explore_sample` similarly → `ctl.has_explore_sample(who)` /
`ctl.explore_sample(...)`. `prepare_phase`, `notify_rotation`, `game_over`
→ the corresponding `ctl.` methods.

## Randomness

`game_rand(g)` → `game_rand(g)` (same LCG on `g.random_seed`). Never reorder
calls to it.

## Errors

`display_error(...); abort()/exit()` → `panic!(...)` with the same message
(they indicate engine invariant violations). `qsort` → stable or unstable
sort with an identical comparator; if the C comparator is inconsistent (e.g.
never returns 0) you **must** reproduce qsort's exact element order: use the
`crate::qsort::qsort` helper, which is a port of the platform qsort used for
parity (call it with the C comparator semantics returning i32).

## Signatures

The full list of cross-module engine functions and their exact Rust
signatures is in `docs/rust-port/ENGINE_API.md`. Do not change a signature
of a function owned by another module; if you need a helper that does not
exist, add a private one in your own file.
