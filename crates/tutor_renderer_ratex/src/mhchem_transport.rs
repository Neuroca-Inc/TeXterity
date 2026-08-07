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
    fragment.starts_with(['+', '-'])
        && source
            .get(argument.opening + 1..span.start)
            .and_then(|prefix| prefix.chars().next_back())
            .is_some_and(char::is_alphabetic)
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
    let occurrence = raw_prefix.match_indices(fragment).count();
    let unit_power = is_unit_power_fragment(source, exact_span);
    let attached_unit_power = argument.mode == "pu"
        && fragment.chars().all(char::is_alphabetic)
        && raw_argument
            .get(relative_end..)
            .is_some_and(|suffix| suffix.starts_with(['+', '-']));
    let mut target =
        target_in_texified(&texified, fragment, argument.mode, occurrence, unit_power)?;
    if attached_unit_power
        && texified
            .get(target.end..)
            .is_some_and(|suffix| suffix.starts_with("^{"))
        && let Some(closing) = matching_brace(&texified, target.end + 1)
    {
        target.end = closing + 1;
    }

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
    if (fragment.starts_with("^{") || fragment.starts_with("_{"))
        && let Some(span) = nth_span(texified, fragment, occurrence)
    {
        return Some(span);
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
