use std::collections::BTreeMap;

use crate::SourceSpan;

use super::{
    ExpandedSource, ExpansionMappingKind, ExpansionProvenance, ExpansionSegment, MacroDefinition,
    MacroExpansionError, MacroProfile, mapped_original_span,
};

impl MacroProfile {
    pub fn expand(&self, source: &str) -> Result<ExpandedSource, MacroExpansionError> {
        let mut current = MappedBuffer::identity(source);
        let mut invocations = 0_usize;

        for depth in 0..self.limits.max_depth {
            let pass = self.expand_pass(&current, depth + 1, &mut invocations)?;
            current = pass.buffer;
            if !pass.changed {
                return Ok(current.finish(source));
            }
        }

        if find_next_profile_macro(&current.text, &self.definitions).is_some() {
            return Err(MacroExpansionError::DepthLimit {
                limit: self.limits.max_depth,
            });
        }
        Ok(current.finish(source))
    }

    fn expand_pass(
        &self,
        input: &MappedBuffer,
        depth: usize,
        invocations: &mut usize,
    ) -> Result<ExpansionPass, MacroExpansionError> {
        let mut output = MappedBuffer::empty();
        output.original_len = input.original_len;
        let mut cursor = 0_usize;
        let mut changed = false;

        while let Some(found) = find_next_profile_macro_from(&input.text, cursor, &self.definitions)
        {
            output.append_mapped_slice(input, SourceSpan::new(cursor, found.start), None);
            let definition = self
                .definitions
                .get(&found.name)
                .expect("macro was located from this profile");
            let invocation = parse_invocation(&input.text, &found, definition.argument_count)?;
            *invocations += 1;
            if *invocations > self.limits.max_invocations {
                return Err(MacroExpansionError::InvocationLimit {
                    limit: self.limits.max_invocations,
                    span: input.original_span_for(invocation.span),
                });
            }

            let output_start = output.text.len();
            let first_piece = output.pieces.len();
            let original_invocation = input.original_span_for(invocation.span);
            append_template(
                &mut output,
                input,
                definition,
                &invocation,
                original_invocation,
            );
            let output_end = output.text.len();
            let provenance = ExpansionProvenance {
                profile_id: self.id.clone(),
                profile_version: self.version,
                macro_name: definition.name.clone(),
                invocation_span: original_invocation,
                expansion_span: SourceSpan::new(output_start, output_end),
                depth,
            };
            for piece in &mut output.pieces[first_piece..] {
                if !piece.provenance.contains(&provenance) {
                    piece.provenance.push(provenance.clone());
                }
            }

            if output.text.len() > self.limits.max_expanded_bytes {
                return Err(MacroExpansionError::OutputLimit {
                    limit: self.limits.max_expanded_bytes,
                    span: original_invocation,
                });
            }
            cursor = invocation.span.end;
            changed = true;
        }
        output.append_mapped_slice(input, SourceSpan::new(cursor, input.text.len()), None);
        if output.text.len() > self.limits.max_expanded_bytes {
            return Err(MacroExpansionError::OutputLimit {
                limit: self.limits.max_expanded_bytes,
                span: SourceSpan::new(0, input.original_len),
            });
        }
        Ok(ExpansionPass {
            buffer: output,
            changed,
        })
    }
}

#[derive(Clone, Debug)]
struct MappedPiece {
    span: SourceSpan,
    original_span: SourceSpan,
    mapping_kind: ExpansionMappingKind,
    provenance: Vec<ExpansionProvenance>,
}

#[derive(Clone, Debug)]
struct MappedBuffer {
    text: String,
    pieces: Vec<MappedPiece>,
    original_len: usize,
}

impl MappedBuffer {
    fn identity(source: &str) -> Self {
        let pieces = if source.is_empty() {
            Vec::new()
        } else {
            vec![MappedPiece {
                span: SourceSpan::new(0, source.len()),
                original_span: SourceSpan::new(0, source.len()),
                mapping_kind: ExpansionMappingKind::Direct,
                provenance: Vec::new(),
            }]
        };
        Self {
            text: source.to_owned(),
            pieces,
            original_len: source.len(),
        }
    }

    fn empty() -> Self {
        Self {
            text: String::new(),
            pieces: Vec::new(),
            original_len: 0,
        }
    }

    fn finish(self, original: &str) -> ExpandedSource {
        let mut segments: Vec<_> = self
            .pieces
            .into_iter()
            .map(|piece| ExpansionSegment {
                expanded_span: piece.span,
                original_span: piece.original_span,
                mapping_kind: piece.mapping_kind,
                provenance: piece.provenance,
            })
            .collect();
        update_final_provenance_spans(&mut segments);
        ExpandedSource {
            original: original.to_owned(),
            expanded: self.text,
            segments,
        }
    }

    fn original_span_for(&self, span: SourceSpan) -> SourceSpan {
        let segments: Vec<_> = self
            .pieces
            .iter()
            .map(|piece| ExpansionSegment {
                expanded_span: piece.span,
                original_span: piece.original_span,
                mapping_kind: piece.mapping_kind,
                provenance: Vec::new(),
            })
            .collect();
        mapped_original_span(&segments, span).unwrap_or(SourceSpan::new(0, self.original_len))
    }

    fn append_literal(
        &mut self,
        text: &str,
        original_span: SourceSpan,
        mapping_kind: ExpansionMappingKind,
        provenance: Vec<ExpansionProvenance>,
    ) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        self.pieces.push(MappedPiece {
            span: SourceSpan::new(start, self.text.len()),
            original_span,
            mapping_kind,
            provenance,
        });
    }

    fn append_mapped_slice(
        &mut self,
        source: &Self,
        slice: SourceSpan,
        force_kind: Option<ExpansionMappingKind>,
    ) {
        if slice.is_empty() {
            return;
        }
        for piece in &source.pieces {
            if !piece.span.intersects(slice) {
                continue;
            }
            let intersection = SourceSpan::new(
                piece.span.start.max(slice.start),
                piece.span.end.min(slice.end),
            );
            let Some(text) = source.text.get(intersection.start..intersection.end) else {
                continue;
            };
            let original_span = proportional_original_span(piece, intersection);
            self.append_literal(
                text,
                original_span,
                force_kind.unwrap_or(piece.mapping_kind),
                piece.provenance.clone(),
            );
        }
        self.original_len = source.original_len;
    }
}

fn update_final_provenance_spans(segments: &mut [ExpansionSegment]) {
    let mut final_spans = BTreeMap::new();
    for segment in &*segments {
        for provenance in &segment.provenance {
            let key = (
                provenance.profile_id.clone(),
                provenance.profile_version,
                provenance.macro_name.clone(),
                provenance.invocation_span,
                provenance.depth,
            );
            final_spans
                .entry(key)
                .and_modify(|span: &mut SourceSpan| *span = span.union(segment.expanded_span))
                .or_insert(segment.expanded_span);
        }
    }
    for segment in segments {
        for provenance in &mut segment.provenance {
            let key = (
                provenance.profile_id.clone(),
                provenance.profile_version,
                provenance.macro_name.clone(),
                provenance.invocation_span,
                provenance.depth,
            );
            if let Some(span) = final_spans.get(&key) {
                provenance.expansion_span = *span;
            }
        }
    }
}

struct ExpansionPass {
    buffer: MappedBuffer,
    changed: bool,
}

#[derive(Clone, Debug)]
struct FoundMacro {
    start: usize,
    command_end: usize,
    name: String,
}

#[derive(Clone, Debug)]
struct Invocation {
    span: SourceSpan,
    argument_contents: Vec<SourceSpan>,
}

fn append_template(
    output: &mut MappedBuffer,
    input: &MappedBuffer,
    definition: &MacroDefinition,
    invocation: &Invocation,
    original_invocation: SourceSpan,
) {
    let bytes = definition.expansion.as_bytes();
    let mut cursor = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        if bytes[index] == b'#'
            && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)
            && bytes[index + 1] != b'0'
        {
            if cursor < index {
                output.append_literal(
                    &definition.expansion[cursor..index],
                    original_invocation,
                    ExpansionMappingKind::MacroLiteral,
                    Vec::new(),
                );
            }
            let argument_index = usize::from(bytes[index + 1] - b'1');
            if let Some(span) = invocation.argument_contents.get(argument_index) {
                output.append_mapped_slice(input, *span, Some(ExpansionMappingKind::MacroArgument));
            }
            index += 2;
            cursor = index;
        } else {
            index += 1;
        }
    }
    if cursor < definition.expansion.len() {
        output.append_literal(
            &definition.expansion[cursor..],
            original_invocation,
            ExpansionMappingKind::MacroLiteral,
            Vec::new(),
        );
    }
}

fn proportional_original_span(piece: &MappedPiece, intersection: SourceSpan) -> SourceSpan {
    if piece.span.len() == piece.original_span.len() {
        let start_offset = intersection.start.saturating_sub(piece.span.start);
        let end_offset = intersection.end.saturating_sub(piece.span.start);
        SourceSpan::new(
            piece.original_span.start + start_offset,
            piece.original_span.start + end_offset,
        )
    } else {
        piece.original_span
    }
}

fn find_next_profile_macro(
    source: &str,
    definitions: &BTreeMap<String, MacroDefinition>,
) -> Option<FoundMacro> {
    find_next_profile_macro_from(source, 0, definitions)
}

fn find_next_profile_macro_from(
    source: &str,
    start: usize,
    definitions: &BTreeMap<String, MacroDefinition>,
) -> Option<FoundMacro> {
    let mut cursor = start;
    while cursor < source.len() {
        let relative = source[cursor..].find('\\')?;
        let slash = cursor + relative;
        let after = slash + 1;
        let next = source.get(after..)?.chars().next()?;
        if !next.is_ascii_alphabetic() {
            cursor = after + next.len_utf8();
            continue;
        }
        let mut end = after;
        for (relative_index, character) in source[after..].char_indices() {
            if !character.is_ascii_alphabetic() {
                break;
            }
            end = after + relative_index + character.len_utf8();
        }
        let name = &source[slash..end];
        if definitions.contains_key(name) {
            return Some(FoundMacro {
                start: slash,
                command_end: end,
                name: name.to_owned(),
            });
        }
        cursor = end;
    }
    None
}

fn parse_invocation(
    source: &str,
    found: &FoundMacro,
    argument_count: u8,
) -> Result<Invocation, MacroExpansionError> {
    let mut cursor = found.command_end;
    let mut arguments = Vec::with_capacity(usize::from(argument_count));
    for argument in 1..=argument_count {
        while let Some(character) = source.get(cursor..).and_then(|rest| rest.chars().next()) {
            if !character.is_whitespace() {
                break;
            }
            cursor += character.len_utf8();
        }
        if source.as_bytes().get(cursor) != Some(&b'{') {
            return Err(MacroExpansionError::MissingArgument {
                macro_name: found.name.clone(),
                argument,
                span: SourceSpan::new(found.start, found.command_end),
            });
        }
        let opening = cursor;
        cursor += 1;
        let content_start = cursor;
        let mut depth = 1_usize;
        while cursor < source.len() {
            let character = source[cursor..]
                .chars()
                .next()
                .expect("cursor remains on a character boundary");
            match character {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        arguments.push(SourceSpan::new(content_start, cursor));
                        cursor += 1;
                        break;
                    }
                }
                _ => {}
            }
            cursor += character.len_utf8();
        }
        if depth != 0 {
            return Err(MacroExpansionError::UnclosedArgument {
                macro_name: found.name.clone(),
                argument,
                span: SourceSpan::new(opening, source.len()),
            });
        }
    }
    Ok(Invocation {
        span: SourceSpan::new(found.start, cursor),
        argument_contents: arguments,
    })
}
