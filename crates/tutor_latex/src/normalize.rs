use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    AccentKind, DiagnosticSet, LatexParser, MacroProfile, MathNodeKind, MathStyleChange, MathTree,
    NodeId,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strictness {
    #[default]
    Learning,
    Canonical,
    ExactSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizationOptions {
    pub strictness: Strictness,
    pub allow_outer_math_delimiters: bool,
    pub spacing_is_essential: bool,
    #[serde(default)]
    pub command_aliases: BTreeMap<String, String>,
    pub macro_profile: Option<MacroProfile>,
}

impl Default for NormalizationOptions {
    fn default() -> Self {
        Self {
            strictness: Strictness::Learning,
            allow_outer_math_delimiters: true,
            spacing_is_essential: false,
            command_aliases: BTreeMap::new(),
            macro_profile: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedAnswer {
    /// Deterministically cleaned source. Normalizing it again is idempotent.
    pub source: String,
    /// Stable structural representation used for equality.
    pub structural_key: String,
    pub tree: MathTree,
}

pub fn normalize(
    source: &str,
    options: &NormalizationOptions,
) -> Result<NormalizedAnswer, DiagnosticSet> {
    let cleaned = lexical_cleanup(source, options);
    let parser = LatexParser::default();
    let tree = if options.strictness == Strictness::Learning {
        if let Some(profile) = &options.macro_profile {
            parser.parse_with_profile(&cleaned, profile)?
        } else {
            parser.parse(&cleaned)?
        }
    } else {
        // Canonical and exact-source drills retain the learner's literal macro
        // choice instead of silently converting it to primitives.
        parser.parse(&cleaned)?
    };

    let structural_key =
        if options.strictness == Strictness::ExactSource || options.spacing_is_essential {
            format!("source:{}:{}", cleaned.len(), cleaned)
        } else {
            structural_key_for(&tree, tree.root, options)
        };

    Ok(NormalizedAnswer {
        source: cleaned,
        structural_key,
        tree,
    })
}

fn lexical_cleanup(source: &str, options: &NormalizationOptions) -> String {
    let normalized_lines = source.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized_lines.trim();
    let without_outer = if options.allow_outer_math_delimiters {
        strip_outer_math_delimiters(trimmed)
    } else {
        trimmed
    };
    if options.spacing_is_essential {
        without_outer.to_owned()
    } else {
        remove_insignificant_whitespace(without_outer)
    }
}

fn strip_outer_math_delimiters(source: &str) -> &str {
    if source.len() >= 2 && source.starts_with('$') && source.ends_with('$') {
        return &source[1..source.len() - 1];
    }
    if source.len() >= 4
        && ((source.starts_with("\\(") && source.ends_with("\\)"))
            || (source.starts_with("\\[") && source.ends_with("\\]")))
    {
        return &source[2..source.len() - 2];
    }
    source
}

/// Removes only whitespace that cannot merge two control-word/name tokens.
/// Text-bearing arguments remain byte-for-byte intact.
fn remove_insignificant_whitespace(source: &str) -> String {
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0_usize;
    let mut pending_text_group = false;
    let mut text_depth = 0_usize;
    let mut previous_was_control_word = false;

    while cursor < source.len() {
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor remains on a UTF-8 boundary");
        if text_depth > 0 {
            output.push(character);
            match character {
                '{' => text_depth += 1,
                '}' => text_depth -= 1,
                _ => {}
            }
            cursor += character.len_utf8();
            continue;
        }

        if character == '\\' {
            let start = cursor;
            cursor += 1;
            let Some(next) = source.get(cursor..).and_then(|rest| rest.chars().next()) else {
                output.push('\\');
                break;
            };
            if next.is_ascii_alphabetic() {
                while let Some(value) = source.get(cursor..).and_then(|rest| rest.chars().next()) {
                    if !value.is_ascii_alphabetic() {
                        break;
                    }
                    cursor += value.len_utf8();
                }
                let command = &source[start..cursor];
                output.push_str(command);
                pending_text_group = matches!(command, "\\text" | "\\operatorname");
                previous_was_control_word = true;
            } else {
                output.push('\\');
                output.push(next);
                cursor += next.len_utf8();
                previous_was_control_word = false;
            }
            continue;
        }

        if character.is_whitespace() {
            let mut next_cursor = cursor + character.len_utf8();
            while let Some(next) = source
                .get(next_cursor..)
                .and_then(|remaining| remaining.chars().next())
            {
                if !next.is_whitespace() {
                    break;
                }
                next_cursor += next.len_utf8();
            }
            let next_is_letter = source
                .get(next_cursor..)
                .and_then(|remaining| remaining.chars().next())
                .is_some_and(|next| next.is_ascii_alphabetic());
            if previous_was_control_word && next_is_letter {
                output.push(' ');
            }
            cursor = next_cursor;
            continue;
        }

        output.push(character);
        if character == '{' && pending_text_group {
            text_depth = 1;
            pending_text_group = false;
        } else if character != '{' {
            pending_text_group = false;
        }
        previous_was_control_word = false;
        cursor += character.len_utf8();
    }
    output
}

pub(crate) fn structural_key_for(
    tree: &MathTree,
    id: NodeId,
    options: &NormalizationOptions,
) -> String {
    let node = tree
        .node(id)
        .expect("normalization only traverses IDs owned by the tree");
    match &node.kind {
        MathNodeKind::Row(children) => {
            let meaningful_children: Vec<_> = children
                .iter()
                .copied()
                .filter(|child| !is_ignored_spacing_node(tree, *child, options))
                .collect();
            structural_key_for_sequence(tree, &meaningful_children, options)
        }
        MathNodeKind::Group(body) => structural_key_for(tree, *body, options),
        MathNodeKind::Symbol(symbol) => atom_key("symbol", &symbol.source),
        MathNodeKind::Command(call) => {
            let name = canonical_command(&call.name, options);
            let arguments = call
                .optional_arguments
                .iter()
                .chain(call.arguments.iter())
                .map(|argument| structural_key_for(tree, *argument, options));
            format!(
                "{}{}",
                atom_key("command", name),
                composite_key("args", arguments)
            )
        }
        MathNodeKind::Fraction {
            numerator,
            denominator,
        } => composite_key(
            "fraction",
            [
                structural_key_for(tree, *numerator, options),
                structural_key_for(tree, *denominator, options),
            ],
        ),
        MathNodeKind::Binomial { upper, lower } => composite_key(
            "binomial",
            [
                structural_key_for(tree, *upper, options),
                structural_key_for(tree, *lower, options),
            ],
        ),
        MathNodeKind::Radical { index, radicand } => composite_key(
            "radical",
            index
                .iter()
                .map(|node| structural_key_for(tree, *node, options))
                .chain(std::iter::once(structural_key_for(
                    tree, *radicand, options,
                ))),
        ),
        MathNodeKind::Scripts { base, sub, sup } => format!(
            "scripts(base={},sub={},sup={})",
            structural_key_for(tree, *base, options),
            sub.map_or_else(
                || "none".to_owned(),
                |node| structural_key_for(tree, node, options)
            ),
            sup.map_or_else(
                || "none".to_owned(),
                |node| structural_key_for(tree, node, options)
            )
        ),
        MathNodeKind::Operator { symbol, limits } => {
            format!(
                "operator({:?},{})",
                limits,
                canonical_command(&symbol.0, options)
            )
        }
        MathNodeKind::UnderOver { base, under, over } => format!(
            "under_over(base={},under={},over={})",
            structural_key_for(tree, *base, options),
            under.map_or_else(
                || "none".to_owned(),
                |node| structural_key_for(tree, node, options)
            ),
            over.map_or_else(
                || "none".to_owned(),
                |node| structural_key_for(tree, node, options)
            )
        ),
        MathNodeKind::Delimited { left, body, right } => delimiter_key(
            &normalized_delimiter(&left.0),
            &normalized_delimiter(&right.0),
            structural_key_for(tree, *body, options),
        ),
        MathNodeKind::Accent { kind, body } => composite_key(
            &format!("accent:{}", accent_name(kind)),
            [structural_key_for(tree, *body, options)],
        ),
        MathNodeKind::Array {
            environment,
            rows,
            alignment,
        } => {
            let rows = rows.iter().map(|row| {
                composite_key(
                    "cells",
                    row.iter()
                        .map(|cell| structural_key_for(tree, *cell, options)),
                )
            });
            format!(
                "array:{}:{alignment:?}{}",
                environment.0,
                composite_key("rows", rows)
            )
        }
        MathNodeKind::EquationGroup { environment, rows } => {
            let rows = rows.iter().map(|row| {
                composite_key(
                    if row.numbered {
                        "numbered"
                    } else {
                        "unnumbered"
                    },
                    row.cells
                        .iter()
                        .map(|cell| structural_key_for(tree, *cell, options)),
                )
            });
            format!("equations:{}{}", environment.0, composite_key("rows", rows))
        }
        MathNodeKind::Chemistry(body) => {
            composite_key("chemistry", [structural_key_for(tree, *body, options)])
        }
        MathNodeKind::ProofTree(proof) => composite_key(
            "proof",
            proof
                .premises
                .iter()
                .map(|node| structural_key_for(tree, *node, options))
                .chain(std::iter::once(structural_key_for(
                    tree,
                    proof.conclusion,
                    options,
                ))),
        ),
        MathNodeKind::Style { style, body } => composite_key(
            &format!("style:{}", style_name(style)),
            [structural_key_for(tree, *body, options)],
        ),
        MathNodeKind::Text(text) => atom_key("text", text),
        MathNodeKind::Error => "error".to_owned(),
    }
}

fn structural_key_for_sequence(
    tree: &MathTree,
    children: &[NodeId],
    options: &NormalizationOptions,
) -> String {
    let mut parts = Vec::new();
    let mut index = 0;
    while index < children.len() {
        if let Some((closing, right)) = fixed_delimiter_end(tree, children, index, options) {
            let body = structural_key_for_sequence(tree, &children[index + 1..closing], options);
            let left = delimiter_atom(tree, children[index], options)
                .expect("fixed delimiter search starts on an opening delimiter");
            parts.push(delimiter_key(&left, &right, body));
            index = closing + 1;
        } else {
            parts.push(structural_key_for(tree, children[index], options));
            index += 1;
        }
    }
    if parts.len() == 1 {
        parts.pop().expect("one structural part")
    } else {
        composite_key("row", parts)
    }
}

fn fixed_delimiter_end(
    tree: &MathTree,
    children: &[NodeId],
    start: usize,
    options: &NormalizationOptions,
) -> Option<(usize, String)> {
    let opening = delimiter_atom(tree, *children.get(start)?, options)?;
    let expected = matching_right_delimiter(&opening)?.to_owned();
    let mut stack = vec![expected];
    for (index, child) in children.iter().copied().enumerate().skip(start + 1) {
        let Some(delimiter) = delimiter_atom(tree, child, options) else {
            continue;
        };
        if stack.last().is_some_and(|right| *right == delimiter) {
            stack.pop();
            if stack.is_empty() {
                return Some((index, delimiter));
            }
        } else if let Some(right) = matching_right_delimiter(&delimiter) {
            stack.push(right.to_owned());
        }
    }
    None
}

fn delimiter_atom(tree: &MathTree, id: NodeId, options: &NormalizationOptions) -> Option<String> {
    let node = tree.node(id)?;
    let source = match &node.kind {
        MathNodeKind::Symbol(symbol) => symbol.source.as_str(),
        MathNodeKind::Command(call)
            if call.arguments.is_empty() && call.optional_arguments.is_empty() =>
        {
            canonical_command(&call.name, options)
        }
        _ => return None,
    };
    let delimiter = normalized_delimiter(source);
    (matching_right_delimiter(&delimiter).is_some() || is_right_delimiter(&delimiter))
        .then_some(delimiter)
}

fn normalized_delimiter(delimiter: &str) -> String {
    match delimiter {
        "\\vert" => "|".to_owned(),
        "\\lVert" | "\\rVert" | "\\Vert" | "\\|" => "\\Vert".to_owned(),
        other => other.to_owned(),
    }
}

fn matching_right_delimiter(left: &str) -> Option<&'static str> {
    match left {
        "(" => Some(")"),
        "[" => Some("]"),
        "<" => Some(">"),
        "\\{" => Some("\\}"),
        "\\langle" => Some("\\rangle"),
        "\\lfloor" => Some("\\rfloor"),
        "\\lceil" => Some("\\rceil"),
        "|" => Some("|"),
        "\\Vert" => Some("\\Vert"),
        _ => None,
    }
}

fn is_right_delimiter(delimiter: &str) -> bool {
    matches!(
        delimiter,
        ")" | "]" | ">" | "\\}" | "\\rangle" | "\\rfloor" | "\\rceil" | "|" | "\\Vert"
    )
}

fn delimiter_key(left: &str, right: &str, body: String) -> String {
    composite_key(&format!("delimited:{left}:{right}"), [body])
}

pub(crate) fn is_ignored_spacing_node(
    tree: &MathTree,
    id: NodeId,
    options: &NormalizationOptions,
) -> bool {
    if options.spacing_is_essential {
        return false;
    }
    tree.node(id).is_some_and(|node| match &node.kind {
        MathNodeKind::Command(call) => is_explicit_spacing_command(&call.name),
        _ => false,
    })
}

/// Fixed-width and named math-space commands whose spelling is pedagogical
/// only when an exercise explicitly makes spacing essential. Commands whose
/// width is supplied by an argument (for example `\hspace{...}`) are excluded:
/// their argument remains part of the parsed structure and cannot be erased as
/// a single atom by this normalizer.
pub(crate) fn is_explicit_spacing_command(name: &str) -> bool {
    matches!(
        name,
        "\\ "
            | "\\,"
            | "\\:"
            | "\\>"
            | "\\;"
            | "\\!"
            | "\\/"
            | "\\quad"
            | "\\qquad"
            | "\\enspace"
            | "\\enskip"
            | "\\thinspace"
            | "\\negthinspace"
            | "\\medspace"
            | "\\negmedspace"
            | "\\thickspace"
            | "\\negthickspace"
            | "\\space"
            | "\\nobreakspace"
            | "\\hfil"
            | "\\hfill"
            | "\\hss"
    )
}

fn canonical_command<'a>(name: &'a str, options: &'a NormalizationOptions) -> &'a str {
    if options.strictness == Strictness::Learning {
        options
            .command_aliases
            .get(name)
            .map_or(name, String::as_str)
    } else {
        name
    }
}

fn atom_key(kind: &str, value: &str) -> String {
    format!("{kind}:{}:{value}", value.len())
}

fn composite_key(kind: &str, children: impl IntoIterator<Item = String>) -> String {
    let children: Vec<_> = children.into_iter().collect();
    let mut result = format!("{kind}[{}]", children.len());
    for child in children {
        result.push_str(&format!("{}:{child}", child.len()));
    }
    result
}

fn accent_name(kind: &AccentKind) -> String {
    match kind {
        AccentKind::Named(name) => name.clone(),
        other => format!("{other:?}"),
    }
}

fn style_name(style: &MathStyleChange) -> String {
    match style {
        MathStyleChange::Named(name) => name.clone(),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_is_idempotent() {
        let options = NormalizationOptions::default();
        let first = normalize("  $x ^ {2}$\r\n", &options).expect("normalized");
        let second = normalize(&first.source, &options).expect("normalized twice");
        assert_eq!(first.source, second.source);
        assert_eq!(first.structural_key, second.structural_key);
    }

    #[test]
    fn text_whitespace_is_preserved() {
        let normalized = normalize("x + \\text{two  words}", &NormalizationOptions::default())
            .expect("normalized");
        assert!(normalized.source.contains("two  words"));
    }

    #[test]
    fn nonessential_explicit_spacing_is_absent_from_structural_keys() {
        let options = NormalizationOptions::default();
        let compact = normalize("xy", &options).expect("compact source");
        for spaced in [
            r"x\,y",
            r"x\:y",
            r"x\;y",
            r"x\!y",
            r"x\quad y",
            r"x\qquad y",
            r"x\thinspace y",
            r"x\negmedspace y",
        ] {
            assert_eq!(
                normalize(spaced, &options)
                    .expect("spaced source")
                    .structural_key,
                compact.structural_key,
                "{spaced} should be structurally spacing-insensitive"
            );
        }
    }

    #[test]
    fn essential_spacing_remains_source_significant() {
        let options = NormalizationOptions {
            spacing_is_essential: true,
            ..NormalizationOptions::default()
        };
        assert_ne!(
            normalize(r"x\,y", &options)
                .expect("spaced source")
                .structural_key,
            normalize("xy", &options)
                .expect("compact source")
                .structural_key
        );
    }
}
