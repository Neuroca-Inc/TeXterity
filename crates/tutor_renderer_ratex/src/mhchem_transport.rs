use tutor_latex::SourceSpan;

use crate::model::PedagogicalRegion;

pub(crate) struct LoweredTarget {
    pub(crate) source: String,
    pub(crate) span: SourceSpan,
}

pub(crate) fn is_argument_span(source: &str, span: SourceSpan) -> bool {
    containing_argument(source, span).is_some()
}

pub(crate) fn is_unit_power_fragment(source: &str, span: SourceSpan) -> bool {
    let Some(argument) = containing_argument(source, span) else {
        return false;
    };
    if argument.mode != "pu" {
        return false;
    }
    let Some(fragment) = source.get(span.start..span.end) else {
        return false;
    };
    (fragment.starts_with(['+', '-']) || fragment.chars().all(|ch| ch.is_ascii_digit()))
        && span.start > argument.opening + 1
        && has_unit_name_before(source, span.start)
}

/// Reproduce RaTeX's public mhchem lowering and locate the lowered TeX owned
/// by one exact tutor source fragment. The caller must still prove complete
/// display-list geometry parity before accepting this transport.
pub(crate) fn lower_target(source: &str, region: &PedagogicalRegion) -> Option<LoweredTarget> {
    // `expanded_span` retains the exact mhchem token even when `render_span`
    // was narrowed to a parse-safe body (as it is for scripts).
    let exact_span = region.expanded_span.unwrap_or(region.render_span);
    let argument = containing_argument(source, exact_span)?;
    let raw_argument = source.get(argument.opening + 1..argument.closing)?;
    let fragment = source.get(exact_span.start..exact_span.end)?.trim();
    if fragment.is_empty() {
        return None;
    }

    let texified = ratex_parser::mhchem::chem_parse_str(raw_argument, argument.mode).ok()?;
    let relative_start = exact_span.start.checked_sub(argument.opening + 1)?;
    let relative_end = exact_span.end.checked_sub(argument.opening + 1)?;
    let raw_prefix = raw_argument.get(..relative_start)?;
    let unit_power = is_unit_power_fragment(source, exact_span);
    let occurrence = if unit_power {
        unit_power_occurrence(raw_argument, relative_start, fragment)
    } else {
        fragment_occurrence(raw_argument, relative_start, fragment)
    };
    let attached_unit_power_end = (argument.mode == "pu"
        && fragment.chars().all(char::is_alphabetic))
    .then(|| unit_power_end(raw_argument, relative_end))
    .flatten();
    let target = if let Some(power_end) = attached_unit_power_end {
        let combined = raw_argument.get(relative_start..power_end)?;
        let lowered = ratex_parser::mhchem::chem_parse_str(combined, argument.mode).ok()?;
        nth_span(
            &texified,
            trim_outer_group(&lowered),
            raw_prefix.match_indices(combined).count(),
        )?
    } else {
        target_in_texified(&texified, fragment, argument.mode, occurrence, unit_power)?
    };

    let mut lowered = String::with_capacity(
        source
            .len()
            .saturating_sub(argument.closing + 1 - argument.command_start)
            .saturating_add(texified.len()),
    );
    lowered.push_str(source.get(..argument.command_start)?);
    let lowered_texified_start = lowered.len();
    lowered.push_str(&texified);
    lowered.push_str(source.get(argument.closing + 1..)?);
    Some(LoweredTarget {
        source: lowered,
        span: SourceSpan::new(
            lowered_texified_start + target.start,
            lowered_texified_start + target.end,
        ),
    })
}

#[derive(Clone, Copy)]
struct MhchemArgument {
    command_start: usize,
    opening: usize,
    closing: usize,
    mode: &'static str,
}

fn containing_argument(source: &str, span: SourceSpan) -> Option<MhchemArgument> {
    let prefix = source.get(..span.start)?;
    let (command_start, mode) = [(prefix.rfind("\\ce{"), "ce"), (prefix.rfind("\\pu{"), "pu")]
        .into_iter()
        .filter_map(|(start, mode)| start.map(|start| (start, mode)))
        .max_by_key(|(start, _)| *start)?;
    let opening = command_start + source.get(command_start..)?.find('{')?;
    let closing = matching_brace(source, opening)?;
    (span.start > opening && span.end <= closing).then_some(MhchemArgument {
        command_start,
        opening,
        closing,
        mode,
    })
}

fn target_in_texified(
    texified: &str,
    fragment: &str,
    mode: &str,
    occurrence: usize,
    unit_power: bool,
) -> Option<SourceSpan> {
    if mode == "pu" && fragment == "//" {
        let start = texified.find("\\mathchoice")?;
        return Some(SourceSpan::new(start, texified.len() - 1));
    }
    if unit_power {
        return nth_span(texified, &format!("^{{{fragment}}}"), occurrence);
    }

    // Script spellings survive mhchem lowering verbatim. They may contain an
    // operator character that also occurs elsewhere, so match the whole
    // script before attempting independent fragment lowering.
    if fragment.starts_with(['^', '_']) {
        let normalized;
        let script = if fragment.get(1..).is_some_and(|body| body.starts_with('{')) {
            fragment
        } else {
            normalized = format!("{}{{{}}}", &fragment[..1], &fragment[1..]);
            &normalized
        };
        if let Some(span) = nth_span(texified, script, occurrence) {
            return Some(span);
        }
    }

    let fixed = match fragment {
        "->" => Some("\\xrightarrow{}"),
        "<-" => Some("\\xleftarrow{}"),
        _ => None,
    };
    let independently_lowered;
    let core = if let Some(fixed) = fixed {
        fixed
    } else {
        independently_lowered = ratex_parser::mhchem::chem_parse_str(fragment, mode).ok()?;
        trim_outer_group(&independently_lowered)
    };
    nth_span(texified, core, occurrence)
}

fn trim_outer_group(mut source: &str) -> &str {
    while source.starts_with('{')
        && source.ends_with('}')
        && matching_brace(source, 0) == Some(source.len() - 1)
    {
        source = &source[1..source.len() - 1];
    }
    source
}

fn nth_span(source: &str, needle: &str, occurrence: usize) -> Option<SourceSpan> {
    if needle.is_empty() {
        return None;
    }
    let (start, _) = source.match_indices(needle).nth(occurrence)?;
    Some(SourceSpan::new(start, start + needle.len()))
}

fn fragment_occurrence(source: &str, before: usize, fragment: &str) -> usize {
    let Some(prefix) = source.get(..before) else {
        return 0;
    };
    if !fragment.chars().all(char::is_alphabetic) {
        return prefix.match_indices(fragment).count();
    }
    prefix
        .match_indices(fragment)
        .filter(|(start, _)| {
            let end = start + fragment.len();
            source
                .get(..*start)
                .and_then(|value| value.chars().next_back())
                .is_none_or(|ch| !ch.is_alphabetic())
                && source
                    .get(end..)
                    .and_then(|value| value.chars().next())
                    .is_none_or(|ch| !ch.is_alphabetic())
        })
        .count()
}

fn unit_power_occurrence(source: &str, before: usize, fragment: &str) -> usize {
    let Some(prefix) = source.get(..before) else {
        return 0;
    };
    prefix
        .match_indices(fragment)
        .filter(|(start, _)| has_unit_name_before(source, *start))
        .count()
}

fn has_unit_name_before(source: &str, power_start: usize) -> bool {
    let Some(prefix) = source.get(..power_start) else {
        return false;
    };
    let mut unit_start = power_start;
    for (index, character) in prefix.char_indices().rev() {
        if !character.is_alphabetic() {
            break;
        }
        unit_start = index;
    }
    unit_start < power_start
        && source
            .get(..unit_start)
            .and_then(|value| value.chars().next_back())
            .is_none_or(|character| !character.is_alphanumeric() && character != '.')
}

fn unit_power_end(source: &str, start: usize) -> Option<usize> {
    let suffix = source.get(start..)?;
    let mut characters = suffix.char_indices();
    let (_, first) = characters.next()?;
    if !first.is_ascii_digit() && !matches!(first, '+' | '-') {
        return None;
    }
    let mut end = start + first.len_utf8();
    for (offset, character) in characters {
        if !character.is_ascii_digit() {
            break;
        }
        end = start + offset + character.len_utf8();
    }
    Some(end)
}

fn matching_brace(source: &str, opening: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, ch) in source.get(opening..)?.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(opening + offset);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{fragment_occurrence, unit_power_occurrence};

    #[test]
    fn alphabetic_occurrences_respect_species_boundaries() {
        let source = "CaCO3 -> CaO + CO2 + CO";
        let first_standalone = source.find("CO2").expect("first standalone CO");
        let second_standalone = source.rfind("CO").expect("second standalone CO");
        assert_eq!(fragment_occurrence(source, first_standalone, "CO"), 0);
        assert_eq!(fragment_occurrence(source, second_standalone, "CO"), 1);
    }

    #[test]
    fn unit_power_occurrences_ignore_scientific_notation_exponents() {
        let source = "6.674e-11 m3 kg-1 s-1";
        let kilogram_power = source.find("kg-1").expect("kilogram power") + 2;
        let second_power = source.find("s-1").expect("second power") + 1;
        assert_eq!(unit_power_occurrence(source, kilogram_power, "-1"), 0);
        assert_eq!(unit_power_occurrence(source, second_power, "-1"), 1);
    }
}
