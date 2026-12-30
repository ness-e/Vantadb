//! IQL grammar — statements sobre los tokens del lexer (FIND-50).
//!
//! Parsers de queries (`FROM`/`MATCH`), DML (`INSERT`/`UPDATE`/`DELETE`/
//! `RELATE`), `SELECT` con JOINs/subqueries y autocomplete. Las primitivas
//! léxicas (`ws`, `ident`, literales) viven en [`super::lexer`].

use nom::{
    branch::alt,
    bytes::complete::{tag, take_while1},
    character::complete::char,
    combinator::{map, not, opt, peek},
    multi::{many0, separated_list1},
    sequence::{delimited, tuple},
    IResult,
};

use super::lexer::{
    ident, non_keyword_ident, parse_finite_f32, parse_literal_field_value, parse_number,
    parse_u128_id, parse_u64_id, parse_vector_lit, string_literal, ws, RESERVED_KEYWORDS,
};
use super::{
    iql_supports, IQL_VERSION_MIN_AGGREGATION, IQL_VERSION_MIN_AS_OF,
    IQL_VERSION_MIN_MEMORY_FILTERS, IQL_VERSION_MIN_PAGINATION, IQL_VERSION_MIN_PROFILE,
};
use crate::node::FieldValue;
use crate::query::*;
use crate::sdk::ValidWindow;
use crate::search_profile::{SearchProfileConfig, SearchProfileMode};

/// Maximum nesting depth for `(SELECT ...)` subqueries in WHERE conditions
/// (FIND-523).
///
/// The grammar recurses `parse_select` → `parse_where_item` →
/// `parse_subquery_condition_inner` → `parse_select`. Without a bound, a
/// ~1 MiB input (the MCP `max_query_length` cap) drives ~30k nested frames
/// and overflows the 2 MiB tokio/`spawn_blocking` stack — a single query
/// took down the process and every in-flight request. The counter is passed
/// **by value** (`depth + 1` on descent) so no return path can leave it
/// unbalanced.
pub const MAX_SUBQUERY_DEPTH: usize = 8;

pub(crate) fn parse_traversal(i: &str) -> IResult<&str, Traversal> {
    let clause_start = i.trim_start();
    let (i, _) = ws(tag("SIGUE"))(i)?;
    let (i, min_depth) = ws(parse_number)(i)?;
    let (i, _) = ws(tag(".."))(i)?;
    let (i, max_depth) = ws(parse_number)(i)?;
    // FIND-525: `SIGUE <min>..<max>` with inverted bounds parsed fine and
    // silently produced zero traversals.
    if min_depth > max_depth {
        return Err(nom::Err::Failure(nom::error::Error::new(
            clause_start,
            nom::error::ErrorKind::Verify,
        )));
    }
    let (i, edge_label) = ws(string_literal)(i)?;
    let (i, target_type) = opt(tuple((ws(tag("TYPE")), ws(ident))))(i)?;
    // `AS <alias>` uses the non-keyword ident so a following `AS OF <ts>`
    // clause is never swallowed as an alias (SCH-03).
    let (i, alias) = opt(tuple((ws(tag("AS")), ws(non_keyword_ident))))(i)?;

    Ok((
        i,
        Traversal {
            min_depth,
            max_depth,
            edge_label,
            target_type: target_type.map(|(_, t)| t),
            alias: alias.map(|(_, a)| a),
        },
    ))
}

pub(crate) fn parse_rel_op(i: &str) -> IResult<&str, RelOp> {
    // Longest match first: `==` must be tried before `=` (otherwise the second
    // `=` is left dangling and the whole condition fails to parse).
    alt((
        map(tag("=="), |_| RelOp::Eq),
        map(tag("!="), |_| RelOp::Neq),
        map(tag(">="), |_| RelOp::Gte),
        map(tag("<="), |_| RelOp::Lte),
        map(tag(">"), |_| RelOp::Gt),
        map(tag("<"), |_| RelOp::Lt),
        map(tag("="), |_| RelOp::Eq),
    ))(i)
}

/// Vector condition: `field ~ "query", min = <score>` (FIND-522).
///
/// `min_score` is a cosine-similarity threshold: it must be finite and in
/// `[0, 1]` (the canonical `min` space, `crate::api::scores`). nom's `float`
/// accepted `nan`/`inf`/`infinity` and overflowing literals (`1e400` →
/// `inf`); `score >= NaN` is always false downstream, so the query returned
/// zero rows with no error — the same observable symptom as a dead embedding
/// provider, via a path FIND-413 could not cover.
/// The `Verify` failure is positioned at the `min` keyword so the executor
/// maps it to a stable message.
fn parse_vector_sim_condition(i: &str) -> IResult<&str, Condition> {
    let (i, field) = ws(ident)(i)?;
    let (i, _) = ws(tag("~"))(i)?;
    let (i, query) = ws(string_literal)(i)?;
    let (i, _) = ws(tag(","))(i)?;
    let min_clause_at = i.trim_start();
    let (i, _) = ws(tag("min"))(i)?;
    let (i, _) = ws(tag("="))(i)?;
    let (i, min_score) = ws(parse_finite_f32)(i)?;
    if !crate::api::scores::is_valid_min_score(min_score) {
        return Err(nom::Err::Failure(nom::error::Error::new(
            min_clause_at,
            nom::error::ErrorKind::Verify,
        )));
    }
    Ok((i, Condition::VectorSim(field, query, min_score)))
}

pub(crate) fn parse_condition(i: &str) -> IResult<&str, Condition> {
    alt((
        // Vector Query: p.bio ~ "rust expert", min = 0.88
        parse_vector_sim_condition,
        // Text Query (phrase): p.bio ~ "neural network" (no min suffix)
        map(
            tuple((ws(ident), ws(tag("~")), ws(string_literal))),
            |(field, _, query)| Condition::TextMatch(field, query),
        ),
        // Relational Query: p.pais = "VZLA", or numeric p.edad > 18, or
        // p.activo = true / p.campo = null. Reuse parse_literal_field_value so the
        // RHS is typed: bare integers parse as Int (i64, exact) and decimals as
        // Float, so the evaluator's same-variant branches give numeric ordering;
        // quoted strings stay String for backward compatibility.
        map(
            tuple((ws(ident), ws(parse_rel_op), ws(parse_literal_field_value))),
            |(field, op, val)| Condition::Relational(field, op, val),
        ),
    ))(i)
}

/// Parse the optional `AS OF <unix-ms>` valid-time clause (SCH-03,
/// ADR-046 §D3), version-gated by [`IQL_VERSION_MIN_AS_OF`].
///
/// Strictness: when the keyword pair is consumed the timestamp is required —
/// a malformed clause is a parse error, never a silent filter drop. Accepted
/// in canonical positions (right after the table spec, after the optional
/// clauses, and — since WIRE-12 — after pagination) so
/// `FROM x AS OF t WHERE ...`, `FROM x WHERE ... AS OF t` and
/// `FROM x LIMIT n AS OF t` all work.
fn parse_as_of_clause(i: &str) -> IResult<&str, Option<u64>> {
    if !iql_supports(IQL_VERSION_MIN_AS_OF) {
        return Ok((i, None));
    }
    let (i, keyword) = opt(tuple((ws(tag("AS")), ws(tag("OF")))))(i)?;
    if keyword.is_none() {
        return Ok((i, None));
    }
    let (i, ts) = ws(parse_u64_id)(i)?;
    Ok((i, Some(ts)))
}

/// Merge the two `AS OF` parse positions (early — right after the table spec —
/// and late — after the last optional clause) into the final clause value,
/// rejecting a **duplicated** clause: keeping the first and silently dropping
/// the second would misreport the query's time scope (SCH-03 review
/// Optional-2). The failure input points at the duplicate clause so the
/// reported line/col is where the user must look; `Executor::execute_hybrid`
/// maps this `Failure(Verify)` at an `AS OF` position to a stable message
/// (`iql_parse_error_message`).
fn merge_as_of_clauses(
    early: Option<u64>,
    late: Option<u64>,
    late_input: &str,
) -> Result<Option<u64>, nom::Err<nom::error::Error<&str>>> {
    if early.is_some() && late.is_some() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            late_input,
            nom::error::ErrorKind::Verify,
        )));
    }
    Ok(early.or(late))
}

/// Keyword at an identifier boundary (FIND-526 class): `VALID` must not match
/// the prefix of `VALIDATED`, so a non-reserved alias keeps working. Same
/// guard as `LIMIT`/`OFFSET`/`HAVING`.
fn keyword<'a>(kw: &'static str) -> impl FnMut(&'a str) -> IResult<&'a str, &'a str> {
    map(
        ws(tuple((
            tag::<&str, &str, nom::error::Error<&str>>(kw),
            not(peek(nom::character::complete::satisfy(|c: char| {
                c.is_alphanumeric() || c == '_'
            }))),
        ))),
        |(matched, _)| matched,
    )
}

/// Committed sub-clause failure (FIND-1133): once a clause keyword is consumed
/// the rest of its sub-clause is required, and every failure is reported at
/// the sub-clause start so the executor maps it to one stable message (same
/// convention as `AS OF` / `LIMIT`).
fn committed_clause<'a, T>(
    clause_at: &'a str,
    parsed: IResult<&'a str, T>,
) -> Result<(&'a str, T), nom::Err<nom::error::Error<&'a str>>> {
    parsed.map_err(|_| {
        nom::Err::Failure(nom::error::Error::new(
            clause_at,
            nom::error::ErrorKind::Verify,
        ))
    })
}

/// `KEEP` (`true`) / `HIDE` (`false`) polarity of a quarantine/supersession
/// filter.
fn parse_keep_hide(i: &str) -> IResult<&str, bool> {
    alt((
        map(keyword("KEEP"), |_| true),
        map(keyword("HIDE"), |_| false),
    ))(i)
}

/// Parse the optional memory-record view filters (FIND-1133), version-gated by
/// [`IQL_VERSION_MIN_MEMORY_FILTERS`].
///
/// One clause, canonical order, single use:
/// `VALID FROM <from_ms> TO <to_ms>` · `MIN CONFIDENCE <score>` ·
/// `KEEP|HIDE QUARANTINED` / `KEEP|HIDE SUPERSEDED` (each at most once, in any
/// relative order).
///
/// Each sub-clause maps 1:1 to the SDK search/list request field of the same
/// name ([`MemoryFilters`]): `VALID FROM a TO b` is the window **overlap**
/// (`valid_at < b && invalid_at > a`), `MIN CONFIDENCE` is the per-request
/// floor, and `KEEP`/`HIDE` are the two values of the boolean (the SDK default
/// of `include_quarantined` is `false` = `HIDE`; of `exclude_superseded` is
/// `false` = `KEEP`).
///
/// Strictness (same rule as `AS OF` / `LIMIT`): once a keyword is consumed the
/// rest of its sub-clause is required and validated (`from < to`, confidence
/// finite in `[0, 1]`) — a malformed clause is a parse error, never a silent
/// filter drop. A duplicated or reordered sub-clause stays as trailing input
/// and is rejected at the statement level.
fn parse_memory_filters(mut i: &str) -> IResult<&str, MemoryFilters> {
    if !iql_supports(IQL_VERSION_MIN_MEMORY_FILTERS) {
        return Ok((i, MemoryFilters::default()));
    }
    let mut filters = MemoryFilters::default();

    // VALID FROM <from_ms> TO <to_ms> — window overlap, never a point probe.
    let clause_at = i;
    if let Ok((rest, _)) = keyword("VALID")(i) {
        let (rest, _) = committed_clause(clause_at, keyword("FROM")(rest))?;
        let (rest, from_ms) = committed_clause(clause_at, ws(parse_u64_id)(rest))?;
        let (rest, _) = committed_clause(clause_at, keyword("TO")(rest))?;
        let (rest, to_ms) = committed_clause(clause_at, ws(parse_u64_id)(rest))?;
        if from_ms >= to_ms {
            return Err(nom::Err::Failure(nom::error::Error::new(
                clause_at,
                nom::error::ErrorKind::Verify,
            )));
        }
        filters.valid_window = Some(ValidWindow { from_ms, to_ms });
        i = rest;
    }

    // MIN CONFIDENCE <score>
    let clause_at = i;
    if let Ok((rest, _)) = keyword("MIN")(i) {
        let (rest, _) = committed_clause(clause_at, keyword("CONFIDENCE")(rest))?;
        let (rest, score) = committed_clause(clause_at, ws(parse_finite_f32)(rest))?;
        if !(0.0..=1.0).contains(&score) {
            return Err(nom::Err::Failure(nom::error::Error::new(
                clause_at,
                nom::error::ErrorKind::Verify,
            )));
        }
        filters.min_confidence = Some(score);
        i = rest;
    }

    // KEEP|HIDE QUARANTINED  /  KEEP|HIDE SUPERSEDED (each at most once, in any
    // relative order). `include_quarantined`: SDK default false = HIDE.
    // `exclude_superseded`: SDK default false = KEEP (the polarity flips).
    loop {
        let clause_at = i;
        let Ok((rest, keep)) = parse_keep_hide(i) else {
            break;
        };
        let (rest, noun) = committed_clause(
            clause_at,
            alt((keyword("QUARANTINED"), keyword("SUPERSEDED")))(rest),
        )?;
        let (slot, value) = if noun == "QUARANTINED" {
            (&mut filters.include_quarantined, keep)
        } else {
            (&mut filters.exclude_superseded, !keep)
        };
        if slot.is_some() {
            // A duplicated sub-clause would silently keep the first value.
            return Err(nom::Err::Failure(nom::error::Error::new(
                clause_at,
                nom::error::ErrorKind::Verify,
            )));
        }
        *slot = Some(value);
        i = rest;
    }

    Ok((i, filters))
}

/// Parse one optional `LIMIT <n>` / `OFFSET <n>` clause (WIRE-12).
///
/// Strictness (same rule as `AS OF`): once the keyword is consumed the count
/// is required — a malformed clause is a parse error, never a silent drop.
/// The keyword is only recognized at a clause boundary (the following
/// character must not continue an identifier), so aliases like `LIMITED`
/// stay valid.
fn parse_pagination_clause<'a>(
    i: &'a str,
    keyword: &'static str,
) -> IResult<&'a str, Option<usize>> {
    let clause_start = i;
    let mut keyword_parser = ws(tuple((
        tag::<&str, &str, nom::error::Error<&str>>(keyword),
        not(peek(nom::character::complete::satisfy(|c: char| {
            c.is_alphanumeric() || c == '_'
        }))),
    )));
    let Ok((i, _)) = keyword_parser(i) else {
        return Ok((clause_start, None));
    };
    match ws(parse_number)(i) {
        Ok((i, n)) => Ok((i, Some(n as usize))),
        Err(_) => Err(nom::Err::Failure(nom::error::Error::new(
            clause_start,
            nom::error::ErrorKind::Verify,
        ))),
    }
}

/// Parse the optional `LIMIT <n>` / `OFFSET <n>` pagination clauses (WIRE-12),
/// version-gated by [`IQL_VERSION_MIN_PAGINATION`].
///
/// Canonical order is `LIMIT` then `OFFSET` (SQL). Reversed or duplicated
/// pagination keywords are rejected as a `Failure` — they would otherwise be
/// left as trailing input and silently ignored by callers.
fn parse_pagination(i: &str) -> IResult<&str, (Option<usize>, Option<usize>)> {
    if !iql_supports(IQL_VERSION_MIN_PAGINATION) {
        return Ok((i, (None, None)));
    }
    let (i, limit) = parse_pagination_clause(i, "LIMIT")?;
    let (i, offset) = parse_pagination_clause(i, "OFFSET")?;
    if ws(tag::<&str, &str, nom::error::Error<&str>>("LIMIT"))(i).is_ok()
        || ws(tag::<&str, &str, nom::error::Error<&str>>("OFFSET"))(i).is_ok()
    {
        return Err(nom::Err::Failure(nom::error::Error::new(
            i,
            nom::error::ErrorKind::Verify,
        )));
    }
    Ok((i, (limit, offset)))
}

/// Parse the optional `WHERE <item> AND <item>...` clause.
///
/// Strictness (same rule as `AS OF` / `LIMIT`): once the `WHERE` keyword is
/// consumed, at least one item is required and every item must parse — a
/// malformed condition is a **parse error**, never a silent drop of the whole
/// filter (FIND-518). The clause used to be wrapped in `opt(...)`: in `nom` an
/// `opt` restores the input on `Err::Error` and returns `None`, so
/// `FROM Doc WHERE n =` parsed as a bare `FROM Doc` and the query ran as an
/// unfiltered scan (`PhysicalScan::open` materialized every node in RAM).
///
/// `keyword_at` is the position of the keyword itself (after the leading
/// whitespace) so the failure points at the clause, not at the statement.
fn parse_where_clause<'a, T, P>(input: &'a str, item: P) -> IResult<&'a str, Option<Vec<T>>>
where
    P: FnMut(&'a str) -> IResult<&'a str, T>,
{
    let keyword_at = input.trim_start();
    let (rest, _) = match ws(tag::<&str, &str, nom::error::Error<&str>>("WHERE"))(input) {
        Ok(parsed) => parsed,
        // No `WHERE` clause: the input is left untouched.
        Err(nom::Err::Error(_)) => return Ok((input, None)),
        Err(e) => return Err(e),
    };

    let malformed = || {
        nom::Err::Failure(nom::error::Error::new(
            keyword_at,
            nom::error::ErrorKind::Verify,
        ))
    };

    let (rest, items) =
        match separated_list1(ws(tag::<&str, &str, nom::error::Error<&str>>("AND")), item)(rest) {
            Ok(parsed) => parsed,
            // The first condition does not parse: the clause is malformed.
            Err(nom::Err::Error(_)) => return Err(malformed()),
            Err(e) => return Err(e),
        };

    // `separated_list1` stops at an `AND` whose condition does not parse and
    // leaves the malformed tail in the remainder — that is a malformed WHERE
    // clause, not trailing input.
    if ws(tag::<&str, &str, nom::error::Error<&str>>("AND"))(rest).is_ok() {
        return Err(malformed());
    }

    Ok((rest, Some(items)))
}

/// Parse a `FROM`/`MATCH` query statement.
pub fn parse_query(i: &str) -> IResult<&str, Query> {
    let (i, _) = ws(alt((tag("FROM"), tag("MATCH"))))(i)?;
    let (i, from_entity) = ws(ident)(i)?;

    // FIND-525: a present-but-malformed `SIGUE` clause is a loud parse
    // error, never a silent "no traversal" downgrade. The old `opt(...)`
    // restored the input on `Err::Error`, so `SIGUE 1..5000000000` (u32
    // overflow) was swallowed and the query ran as a plain scan. Peek the
    // keyword first (identifier boundary, so `SIGUEME` stays a valid alias);
    // once committed, any failure is normalized to a `Verify` failure
    // positioned at the clause for a stable executor message.
    let sigue_at = i.trim_start();
    let sigue_ahead = ws(tuple((
        tag::<&str, &str, nom::error::Error<&str>>("SIGUE"),
        not(peek(nom::character::complete::satisfy(|c: char| {
            c.is_alphanumeric() || c == '_'
        }))),
    )))(i)
    .is_ok();
    let (i, traversal) = if sigue_ahead {
        match parse_traversal(i) {
            Ok((rest, t)) => (rest, Some(t)),
            Err(nom::Err::Error(_)) | Err(nom::Err::Failure(_)) => {
                return Err(nom::Err::Failure(nom::error::Error::new(
                    sigue_at,
                    nom::error::ErrorKind::Verify,
                )));
            }
            Err(e) => return Err(e),
        }
    } else {
        (i, None)
    };

    let (i, target_alias) = opt(ws(non_keyword_ident))(i)?;
    let target_alias = target_alias.unwrap_or_else(|| "target".to_string());

    let (i, as_of_early) = parse_as_of_clause(i)?;

    let (i, where_clause) = parse_where_clause(i, parse_condition)?;

    let (i, fetch) = opt(tuple((
        ws(tag("FETCH")),
        separated_list1(ws(char(',')), ws(ident)),
    )))(i)?;

    let (i, rank_by) = opt(tuple((ws(tag("RANK BY")), ws(ident), opt(ws(tag("DESC"))))))(i)?;

    let (i, temperature) = opt(tuple((
        ws(tag("WITH")),
        ws(tag("TEMPERATURE")),
        ws(parse_finite_f32),
    )))(i)?;

    let (i, owner_role) = opt(tuple((ws(tag("ROLE")), ws(string_literal))))(i)?;

    let (i, search_profile) = if iql_supports(IQL_VERSION_MIN_PROFILE) {
        opt(tuple((
            ws(tag("PROFILE")),
            ws(parse_profile_mode),
            opt(tuple((ws(tag("rrf_k")), ws(parse_number)))),
            opt(tuple((ws(tag("candidate_k")), ws(parse_number)))),
        )))(i)?
    } else {
        (i, None)
    };

    let as_of_late_start = i;
    let (i, as_of_late) = parse_as_of_clause(i)?;
    // Memory-record view filters (FIND-1133): after the late `AS OF`, before
    // pagination. One clause, canonical order, single use.
    let (i, memory_filters) = parse_memory_filters(i)?;
    let (i, (limit, offset)) = parse_pagination(i)?;
    let as_of_tail_start = i;
    let (i, as_of_tail) = parse_as_of_clause(i)?;
    let as_of_ms = merge_as_of_clauses(
        merge_as_of_clauses(as_of_early, as_of_late, as_of_late_start)?,
        as_of_tail,
        as_of_tail_start,
    )?;

    Ok((
        i,
        Query {
            from_entity,
            traversal,
            target_alias,
            where_clause,
            fetch: fetch.map(|(_, f)| f),
            rank_by: rank_by.map(|(_, f, d)| RankBy {
                field: f,
                desc: d.is_some(),
            }),
            temperature: temperature.map(|(_, _, t)| t),
            owner_role: owner_role.map(|(_, r)| r),
            search_profile: search_profile.map(|(_, mode, rrf, cand)| SearchProfileConfig {
                mode,
                rrf_k: rrf.map(|(_, n)| n as usize),
                candidate_k: cand.map(|(_, n)| n as usize),
                ..Default::default()
            }),
            as_of_ms,
            limit,
            offset,
            memory_filters,
        },
    ))
}

/// Parse el modo de un perfil de búsqueda: keyword | vector | hybrid (MEM-01).
pub(crate) fn parse_profile_mode(i: &str) -> IResult<&str, SearchProfileMode> {
    alt((
        map(tag("keyword"), |_| SearchProfileMode::Keyword),
        map(tag("vector"), |_| SearchProfileMode::Vector),
        map(tag("hybrid"), |_| SearchProfileMode::Hybrid),
    ))(i)
}

// ─── DML (Data Manipulation Language) ──────────────────────────

pub(crate) fn parse_field_assign(i: &str) -> IResult<&str, (String, FieldValue)> {
    let (i, key) = ws(ident)(i)?;
    let (i, _) = ws(char(':'))(i)?;
    let (i, val) = ws(parse_literal_field_value)(i)?;
    Ok((i, (key, val)))
}

pub(crate) fn parse_insert(i: &str) -> IResult<&str, InsertStatement> {
    let (i, _) = ws(tag("INSERT"))(i)?;
    let (i, _) = ws(tag("NODE#"))(i)?;
    let (i, node_id) = ws(parse_u128_id)(i)?;
    let (i, _) = ws(tag("TYPE"))(i)?;
    let (i, node_type) = ws(ident)(i)?;

    let (i, fields) = delimited(
        ws(char('{')),
        opt(separated_list1(ws(char(',')), ws(parse_field_assign))),
        ws(char('}')),
    )(i)?;
    let fields = fields.unwrap_or_default().into_iter().collect();

    let (i, vector) = opt(tuple((ws(tag("VECTOR")), ws(parse_vector_lit))))(i)?;

    Ok((
        i,
        InsertStatement {
            node_id,
            node_type,
            fields,
            vector: vector.map(|(_, v)| v),
        },
    ))
}

pub(crate) fn parse_update_field_expr(i: &str) -> IResult<&str, (String, FieldValue)> {
    let (i, key) = ws(ident)(i)?;
    let (i, _) = ws(char('='))(i)?;
    let (i, val) = ws(parse_literal_field_value)(i)?;
    Ok((i, (key, val)))
}

pub(crate) fn parse_update(i: &str) -> IResult<&str, UpdateStatement> {
    let (i, _) = ws(tag("UPDATE"))(i)?;
    let (i, _) = ws(tag("NODE#"))(i)?;
    let (i, node_id) = ws(parse_u128_id)(i)?;
    let (i, _) = ws(tag("SET"))(i)?;

    let (i, vector_only) = opt(tuple((ws(tag("VECTOR")), ws(parse_vector_lit))))(i)?;

    if let Some((_, vec)) = vector_only {
        return Ok((
            i,
            UpdateStatement {
                node_id,
                fields: std::collections::BTreeMap::new(),
                vector: Some(vec),
            },
        ));
    }

    let (i, parsed_fields) = separated_list1(ws(char(',')), ws(parse_update_field_expr))(i)?;
    let fields = parsed_fields.into_iter().collect();

    Ok((
        i,
        UpdateStatement {
            node_id,
            fields,
            vector: None,
        },
    ))
}

pub(crate) fn parse_delete(i: &str) -> IResult<&str, DeleteStatement> {
    let (i, _) = ws(tag("DELETE"))(i)?;
    let (i, _) = ws(tag("NODE#"))(i)?;
    let (i, node_id) = ws(parse_u128_id)(i)?;
    Ok((i, DeleteStatement { node_id }))
}

pub(crate) fn parse_relate(i: &str) -> IResult<&str, RelateStatement> {
    let (i, _) = ws(tag("RELATE"))(i)?;
    let (i, _) = ws(tag("NODE#"))(i)?;
    let (i, source_id) = ws(parse_u128_id)(i)?;
    let (i, _) = ws(tag("--\""))(i)?;
    let (i, label) = ws(take_while1(|c| c != '"'))(i)?;
    let (i, _) = ws(tag("\"-->"))(i)?;
    let (i, _) = ws(tag("NODE#"))(i)?;
    let (i, target_id) = ws(parse_u128_id)(i)?;

    // FIND-522: a NaN edge weight would be stored silently.
    let (i, weight) = opt(tuple((ws(tag("WEIGHT")), ws(parse_finite_f32))))(i)?;

    Ok((
        i,
        RelateStatement {
            source_id,
            target_id,
            label: label.to_string(),
            weight: weight.map(|(_, w)| w),
        },
    ))
}

pub(crate) fn parse_insert_message(i: &str) -> IResult<&str, InsertMessageStatement> {
    let (i, _) = ws(tag("INSERT"))(i)?;
    let (i, _) = ws(tag("MESSAGE"))(i)?;

    let (i, msg_role) = alt((
        map(ws(tag("SYSTEM")), |_| "system".to_string()),
        map(ws(tag("USER")), |_| "user".to_string()),
        map(ws(tag("ASSISTANT")), |_| "assistant".to_string()),
    ))(i)?;

    let (i, content) = ws(string_literal)(i)?;

    let (i, _) = ws(tag("TO"))(i)?;
    let (i, _) = ws(tag("THREAD#"))(i)?;
    let (i, thread_id) = ws(parse_u128_id)(i)?;

    Ok((
        i,
        InsertMessageStatement {
            msg_role,
            content,
            thread_id,
        },
    ))
}

// ─── SELECT / JOIN / Subquery ──────────────────────────────────

pub(crate) fn parse_join_on(i: &str) -> IResult<&str, (String, String)> {
    let (i, _) = ws(tag("ON"))(i)?;
    let (i, left_field) = ws(ident)(i)?;
    let (i, _) = ws(tag("="))(i)?;
    let (i, right_field) = ws(ident)(i)?;
    Ok((i, (left_field, right_field)))
}

pub(crate) fn parse_join_clause(i: &str) -> IResult<&str, JoinClause> {
    let (i, _) = ws(tag("JOIN"))(i)?;
    let (i, entity) = ws(ident)(i)?;
    let (i, alias) = ws(ident)(i)?;
    let (i, (left_field, right_field)) = parse_join_on(i)?;
    Ok((
        i,
        JoinClause {
            entity,
            alias,
            left_field,
            right_field,
        },
    ))
}

/// Subquery comparison `field op (SELECT ...)`. `depth` counts enclosing
/// subqueries; the descent into `parse_select_depth` carries `depth + 1`
/// (FIND-523).
fn parse_subquery_condition_inner(i: &str, depth: usize) -> IResult<&str, SubqueryCondition> {
    let (i, field) = ws(ident)(i)?;
    let (i, op) = ws(parse_rel_op)(i)?;
    let (i, _) = ws(tag("("))(i)?;
    let (i, subquery) = parse_select_depth(i, depth + 1)?;
    // `AS OF` / memory-record view filters inside a subquery would be silently
    // dropped (sub-plans carry no valid-time filter and no memory view) — fail
    // fast instead (SCH-03, FIND-1133).
    if subquery.as_of_ms.is_some() || !subquery.memory_filters.is_empty() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            i,
            nom::error::ErrorKind::Verify,
        )));
    }
    let (i, _) = ws(tag(")"))(i)?;
    Ok((
        i,
        SubqueryCondition {
            field,
            op,
            subquery: Box::new(subquery),
        },
    ))
}

/// Parse a single WHERE item — either a regular condition or a subquery condition.
fn parse_where_item_at_depth(i: &str, depth: usize) -> IResult<&str, WhereItem> {
    // Peek ahead: if after field + op we see '(', it's a subquery.
    // We try subquery first; if it fails with a recoverable error, fall back to
    // a regular condition. A `Failure` (e.g. `AS OF` inside the subquery,
    // SCH-03) propagates so the malformed query never silently drops its
    // WHERE clause.
    match parse_subquery_condition_inner(i, depth) {
        Ok((rest, subq)) => return Ok((rest, WhereItem::Subquery(subq))),
        Err(err @ nom::Err::Failure(_)) => return Err(err),
        Err(_) => {}
    }
    let (rest, cond) = parse_condition(i)?;
    Ok((rest, WhereItem::Condition(cond)))
}

/// A single WHERE item — either a relational/vector condition or a subquery comparison.
#[derive(Debug, Clone, PartialEq)]
pub enum WhereItem {
    /// Regular condition (relational or vector).
    Condition(Condition),
    /// Subquery comparison (e.g. `field op (SELECT ...)`).
    Subquery(SubqueryCondition),
}

// ─── Aggregations (WIRE-13) ────────────────────────────────────

/// One item of the `SELECT` projection list.
enum SelectItem {
    /// Plain field projection.
    Field(String),
    /// Aggregate function call (`COUNT(*)`, `COUNT(field)`, `SUM(field)`).
    Aggregate(AggregateFunc),
}

/// Parse one aggregate function call: `COUNT(*)`, `COUNT(field)`, `SUM(field)`
/// (WIRE-13). Function names are case-sensitive UPPERCASE keywords; the
/// required `(` right after the name is the identifier boundary, so `COUNTER`
/// or `SUMMARY` stay plain identifiers.
fn parse_aggregate_func(i: &str) -> IResult<&str, AggregateFunc> {
    alt((
        map(
            tuple((
                ws(tag("COUNT")),
                ws(char('(')),
                ws(char('*')),
                ws(char(')')),
            )),
            |_| AggregateFunc::Count,
        ),
        map(
            tuple((ws(tag("COUNT")), ws(char('(')), ws(ident), ws(char(')')))),
            |(_, _, field, _)| AggregateFunc::CountField(field),
        ),
        map(
            tuple((ws(tag("SUM")), ws(char('(')), ws(ident), ws(char(')')))),
            |(_, _, field, _)| AggregateFunc::Sum(field),
        ),
        map(
            tuple((ws(tag("AVG")), ws(char('(')), ws(ident), ws(char(')')))),
            |(_, _, field, _)| AggregateFunc::Avg(field),
        ),
        map(
            tuple((ws(tag("MIN")), ws(char('(')), ws(ident), ws(char(')')))),
            |(_, _, field, _)| AggregateFunc::Min(field),
        ),
        map(
            tuple((ws(tag("MAX")), ws(char('(')), ws(ident), ws(char(')')))),
            |(_, _, field, _)| AggregateFunc::Max(field),
        ),
    ))(i)
}

/// Parse the optional `HAVING` clause (FIND-316): relational conditions over
/// aggregate output names / group fields, `AND`-chained, in SQL position
/// (after `GROUP BY`). Only `Condition::Relational` is admitted — vector/text
/// conditions have no meaning over synthetic aggregate rows. Absent clause
/// yields an empty vec; a consumed `HAVING` keyword requires ≥1 condition.
fn parse_having_clause(i: &str) -> IResult<&str, Vec<Condition>> {
    let (i, keyword) = opt(ws(tuple((
        tag("HAVING"),
        not(peek(nom::character::complete::satisfy(satisfy_ident_cont))),
    ))))(i)?;
    if keyword.is_none() {
        return Ok((i, Vec::new()));
    }
    let relational = map(
        tuple((ws(ident), ws(parse_rel_op), ws(parse_literal_field_value))),
        |(field, op, val)| Condition::Relational(field, op, val),
    );
    // Same keyword-boundary guard as `HAVING` itself (review FIND-316 #5):
    // a bare `tag("AND")` would accept `ANDcount` as AND + field `count`.
    let and_sep = ws(tuple((
        tag("AND"),
        not(peek(nom::character::complete::satisfy(satisfy_ident_cont))),
    )));
    let (i, conds) = separated_list1(and_sep, relational)(i)?;
    Ok((i, conds))
}

fn satisfy_ident_cont(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Parse one `SELECT`-list item: an aggregate function call (from
/// [`IQL_VERSION_MIN_AGGREGATION`] onwards) or a plain field projection.
fn parse_select_item(i: &str) -> IResult<&str, SelectItem> {
    if iql_supports(IQL_VERSION_MIN_AGGREGATION) {
        if let Ok((rest, func)) = parse_aggregate_func(i) {
            return Ok((rest, SelectItem::Aggregate(func)));
        }
    }
    let (i, field) = ident(i)?;
    Ok((i, SelectItem::Field(field)))
}

/// Parse the `SELECT` projection list: `*`, plain field idents, or aggregate
/// function calls (WIRE-13).
///
/// The mixed plain-field/aggregate rejection lives in [`parse_select`] (it
/// needs the statement start position for a stable failure position).
fn parse_select_list(i: &str) -> IResult<&str, (Vec<String>, Vec<AggregateFunc>)> {
    if let Ok((rest, _)) = ws(tag::<&str, &str, nom::error::Error<&str>>("*"))(i) {
        return Ok((rest, (Vec::new(), Vec::new())));
    }
    let (i, items) = separated_list1(ws(char(',')), ws(parse_select_item))(i)?;
    let mut projections = Vec::new();
    let mut aggregates = Vec::new();
    for item in items {
        match item {
            SelectItem::Field(field) => projections.push(field),
            SelectItem::Aggregate(func) => aggregates.push(func),
        }
    }
    Ok((i, (projections, aggregates)))
}

/// Parse a `SELECT` query with optional JOINs and subqueries.
pub fn parse_select(i: &str) -> IResult<&str, SelectStatement> {
    parse_select_depth(i, 0)
}

fn parse_select_depth(i: &str, depth: usize) -> IResult<&str, SelectStatement> {
    // FIND-523: bound the recursive descent before doing any work — the
    // `TooLarge` failure propagates (nothing retries on `Failure`) and the
    // executor maps it to a stable depth message.
    if depth > MAX_SUBQUERY_DEPTH {
        return Err(nom::Err::Failure(nom::error::Error::new(
            i,
            nom::error::ErrorKind::TooLarge,
        )));
    }
    let stmt_start = i;
    let (i, _) = ws(tag("SELECT"))(i)?;

    // Projections: `*`, comma-separated identifiers, or aggregate function
    // calls (WIRE-13).
    let (i, (projections, aggregates)) = parse_select_list(i)?;

    // Mixing plain fields with aggregates is a loud parse error (group keys
    // come from `GROUP BY` and are always included in each output row, so a
    // mixed list has no defined semantics here). Position: statement start —
    // a whole-statement problem.
    if !projections.is_empty() && !aggregates.is_empty() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            stmt_start,
            nom::error::ErrorKind::Fail,
        )));
    }

    let (i, _) = ws(tag("FROM"))(i)?;
    let (i, from_entity) = ws(ident)(i)?;
    let (i, from_alias) = opt(ws(non_keyword_ident))(i)?;
    // Default alias matches `parse_query` (and its docs): "target".
    let from_alias = from_alias.unwrap_or_else(|| "target".to_string());

    // Parse zero or more JOIN clauses
    let (i, join_clauses) = many0(parse_join_clause)(i)?;

    // `AS OF` right after the table spec (`SELECT * FROM ns AS OF t WHERE ...`).
    let as_of_early_pos = i;
    let (i, as_of_early) = parse_as_of_clause(i)?;

    // Build FromClause tree from JOINs
    let from = if join_clauses.is_empty() {
        FromClause::Single {
            entity: from_entity,
            alias: from_alias,
        }
    } else {
        let mut current = FromClause::Single {
            entity: from_entity,
            alias: from_alias,
        };
        for jc in join_clauses {
            current = FromClause::Join {
                left: Box::new(current),
                right: Box::new(FromClause::Single {
                    entity: jc.entity,
                    alias: jc.alias,
                }),
                left_field: jc.left_field,
                right_field: jc.right_field,
            };
        }
        current
    };

    // WHERE clause with mixed regular and subquery conditions — the depth
    // counter is threaded by value into the subquery arm (FIND-523).
    let (i, where_items) = parse_where_clause(i, |i| parse_where_item_at_depth(i, depth))?;

    // `GROUP BY <field>[, <field>...]` (WIRE-13 single; FIND-316 composite
    // key): SQL position (after WHERE, before the tail clauses).
    let group_by_start = i;
    let (i, group_fields): (_, Vec<String>) = if iql_supports(IQL_VERSION_MIN_AGGREGATION) {
        let (i, clause) = opt(tuple((
            ws(tag("GROUP")),
            ws(tag("BY")),
            ws(separated_list1(ws(char(',')), ws(ident))),
        )))(i)?;
        (i, clause.map(|(_, _, fields)| fields).unwrap_or_default())
    } else {
        (i, Vec::new())
    };
    let group_by = group_fields.first().cloned();

    // `HAVING <cond> [AND <cond>...]` (FIND-316): post-aggregation filter,
    // right after GROUP BY and before the tail clauses.
    let having_start = i;
    let (i, having) = if iql_supports(IQL_VERSION_MIN_AGGREGATION) {
        parse_having_clause(i)?
    } else {
        (i, Vec::new())
    };

    let (i, temperature) = opt(tuple((
        ws(tag("WITH")),
        ws(tag("TEMPERATURE")),
        ws(parse_finite_f32),
    )))(i)?;

    let as_of_late_start = i;
    let (i, as_of_late) = parse_as_of_clause(i)?;
    // Memory-record view filters (FIND-1133): same position and strictness as
    // on the FROM/MATCH surface (after the late `AS OF`, before pagination).
    let memory_filters_at = i;
    let (i, memory_filters) = parse_memory_filters(i)?;
    let (i, (limit, offset)) = parse_pagination(i)?;
    let as_of_tail_start = i;
    let (i, as_of_tail) = parse_as_of_clause(i)?;
    let as_of_pos = if as_of_early.is_some() {
        as_of_early_pos
    } else if as_of_late.is_some() {
        as_of_late_start
    } else {
        as_of_tail_start
    };
    let as_of_ms = merge_as_of_clauses(
        merge_as_of_clauses(as_of_early, as_of_late, as_of_late_start)?,
        as_of_tail,
        as_of_tail_start,
    )?;

    // WIRE-13 aggregation restriction (fail loud, never silent misapply):
    // `AS OF` filters valid-time post-plan; over synthetic aggregate rows it
    // would be a silent no-op → reject (same pattern as subquery + AS OF;
    // valid-time-aware pre-aggregation is FIND-316d, deferred). FIND-316
    // lifts the LIMIT/OFFSET and multi-field GROUP BY rejections: they now
    // compile post-aggregate over groups in first-seen order.
    if !aggregates.is_empty() && as_of_ms.is_some() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            as_of_pos,
            nom::error::ErrorKind::Fail,
        )));
    }
    // Same rule for the memory-record view filters (FIND-1133): they run
    // post-plan, and an aggregate output is a synthetic row, not a memory
    // record → the filter would be a silent no-op.
    if !aggregates.is_empty() && !memory_filters.is_empty() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            memory_filters_at,
            nom::error::ErrorKind::Fail,
        )));
    }
    // `GROUP BY` requires at least one aggregate and no field may collide
    // with an aggregate output name or repeat within the key list — the
    // output row carries the keys plus one field per aggregate, so a
    // collision/repeat would silently overwrite a key.
    if !group_fields.is_empty() {
        let collides = group_fields
            .iter()
            .any(|field| aggregates.iter().any(|func| func.output_name() == *field));
        let mut seen = std::collections::HashSet::new();
        let duplicated = group_fields.iter().any(|field| !seen.insert(field));
        if aggregates.is_empty() || collides || duplicated {
            return Err(nom::Err::Failure(nom::error::Error::new(
                group_by_start,
                nom::error::ErrorKind::Fail,
            )));
        }
    }
    // `HAVING` requires aggregates and every referenced field must be an
    // aggregate output name or a group field (FIND-316) — filtering on an
    // unknown output would silently drop every group.
    if !having.is_empty() {
        let known = |field: &str| {
            group_fields.iter().any(|f| f == field)
                || aggregates.iter().any(|func| func.output_name() == field)
        };
        let unknown = having.iter().any(|cond| match cond {
            Condition::Relational(field, _, _) => !known(field),
            _ => true,
        });
        if aggregates.is_empty() || unknown {
            return Err(nom::Err::Failure(nom::error::Error::new(
                having_start,
                nom::error::ErrorKind::Fail,
            )));
        }
    }

    // Split where_items into regular conditions and subquery conditions
    let (where_conds, subq_conds) = match where_items {
        Some(items) => {
            let mut conds = Vec::new();
            let mut subqs = Vec::new();
            for item in items {
                match item {
                    WhereItem::Condition(c) => conds.push(c),
                    WhereItem::Subquery(s) => subqs.push(s),
                }
            }
            (Some(conds), subqs)
        }
        None => (None, Vec::new()),
    };

    Ok((
        i,
        SelectStatement {
            projections,
            from,
            where_clause: where_conds,
            subquery_conditions: subq_conds,
            temperature: temperature.map(|(_, _, t)| t),
            as_of_ms,
            limit,
            offset,
            aggregates,
            group_by,
            // FIND-316: single-field keeps the legacy `group_by` only;
            // multi-field fills `group_by_fields` (with `group_by` = first
            // key for backward compatibility).
            group_by_fields: if group_fields.len() > 1 {
                group_fields
            } else {
                Vec::new()
            },
            having,
            memory_filters,
        },
    ))
}

// ─── Entry Point ───────────────────────────────────────────────

/// Strictness: a statement is fully consumed or it is a parse error.
///
/// Once a statement is parsed, any leftover input is rejected — the only
/// tolerated remainder is a statement terminator (`;`, used by the REPL and
/// the CLI). Without this, a clause written after the parsed surface
/// (`FROM x LIMIT 5 WHERE ...`, `SELECT COUNT(*) FROM x GROUP BY g WHERE ...`,
/// `FROM Doc WHERE a = 1, b = 2`, `PROFILE bogus`, `INSERT ... LINK ...`) was
/// left as trailing input and silently ignored by the executor (FIND-312 /
/// FIND-518 / FIND-519 class): the query ran *without* the clause, which is
/// more misleading than the pre-feature loud failure.
///
/// Applied at the statement entry point (not inside `parse_select`) so
/// subqueries — where the caller consumes the closing `)` — keep parsing.
///
/// The failure is reported with `ErrorKind::Eof` (nom's "there is leftover
/// input" kind) so the executor can map it to a stable message distinct from
/// the clause-level failures (`Verify` / `Fail`).
fn reject_trailing_input(rest: &str) -> Result<(), nom::Err<nom::error::Error<&str>>> {
    let trailing = rest.trim();
    if !trailing.trim_end_matches(';').trim().is_empty() {
        return Err(nom::Err::Failure(nom::error::Error::new(
            rest.trim_start(),
            nom::error::ErrorKind::Eof,
        )));
    }
    Ok(())
}

/// Parse any supported VantaQL statement (query, insert, update, delete, relate).
pub fn parse_statement(i: &str) -> IResult<&str, Statement> {
    let (rest, stmt) = alt((
        map(parse_insert_message, Statement::InsertMessage), // Must be before parse_insert to prevent shadowing
        map(parse_insert, Statement::Insert),
        map(parse_update, Statement::Update),
        map(parse_delete, Statement::Delete),
        map(parse_relate, Statement::Relate),
        map(parse_select, Statement::Select), // Must be before parse_query (SELECT would match as alias)
        map(parse_query, Statement::Query),
    ))(i)?;
    // WIRE-13: `GROUP BY` is a SELECT surface — on FROM/MATCH it would become
    // silently ignored trailing input (FIND-312 class) and return ungrouped
    // rows. Fail loud with a stable message (mapped in
    // `Executor::iql_parse_error_message`). Checked before the generic
    // trailing-input rejection so the message stays the specific one.
    if matches!(stmt, Statement::Query(_)) && rest.trim_start().starts_with("GROUP") {
        return Err(nom::Err::Failure(nom::error::Error::new(
            i,
            nom::error::ErrorKind::Fail,
        )));
    }
    reject_trailing_input(rest)?;
    Ok((rest, stmt))
}

// ─── Autocomplete (VS-CORE-06) ──────────────────────────────────

/// Multi-token keywords the grammar parses as a single clause. Offered as one
/// completion on top of [`RESERVED_KEYWORDS`].
pub(crate) const EXTRA_AUTOCOMPLETE_KEYWORDS: &[&str] = &["RANK BY", "WITH TEMPERATURE", "AS OF"];

pub(crate) fn is_keyword_token(token: &str) -> bool {
    RESERVED_KEYWORDS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(token))
}

/// Autocomplete candidates for an IQL editor prefix (VS-CORE-06).
///
/// Returns the completions for the token being typed at the end of `prefix`:
/// IQL keywords (single and multi-word, case-insensitive prefix match) plus
/// identifier tokens already present in the typed text (entity / alias / field
/// names) that extend the current token. Sorted and deduplicated.
///
/// Token-level shim over the statement grammar: `parse_statement` rejects
/// partial input, so completion matches the token stream against the same
/// keyword table the parser uses instead of parsing the prefix.
pub fn autocomplete_prefix(prefix: &str) -> Vec<String> {
    let current = prefix.split_whitespace().next_back().unwrap_or_default();
    let current_lower = current.to_ascii_lowercase();

    let mut out: Vec<String> = RESERVED_KEYWORDS
        .iter()
        .chain(EXTRA_AUTOCOMPLETE_KEYWORDS)
        .filter(|kw| kw.to_ascii_lowercase().starts_with(&current_lower))
        .map(|s| s.to_string())
        .collect();

    // Identifier tokens already present in the statement that extend the
    // current token (e.g. reusing the entity name while typing a WHERE
    // condition). Skip when the current token is empty — at a clause boundary
    // the full keyword list is the useful suggestion, not a dump of every
    // identifier.
    if !current.is_empty() {
        for token in prefix.split_whitespace() {
            if token != current
                && !is_keyword_token(token)
                && token.to_ascii_lowercase().starts_with(&current_lower)
            {
                out.push(token.to_string());
            }
        }
    }

    out.sort();
    out.dedup();
    out
}
