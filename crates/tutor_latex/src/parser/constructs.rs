use crate::{
    AnswerDiagnostic, ColumnAlignment, Delimiter, DiagnosticCategory, DiagnosticCode,
    EnvironmentKind, EquationRow, MathNodeKind, NodeId, PedagogicalGrouping, SourceSpan, Token,
    TokenKind,
};

use super::state::{ParserState, Stop};

impl ParserState {
    pub(super) fn parse_chemistry(&mut self, command: &str, command_span: SourceSpan) -> NodeId {
        self.skip_whitespace();
        let Some(opening) = self
            .tokens
            .get(self.position)
            .filter(|token| matches!(token.kind, TokenKind::BeginGroup))
            .cloned()
        else {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::MissingArgument,
                    DiagnosticCategory::MissingArgument,
                    format!("`{command}` requires a braced chemistry or units argument."),
                    Some(self.expanded.original_span_for(command_span)),
                )
                .with_repair_hint("Add the domain expression in `{...}`."),
            );
            return self.add_node(
                MathNodeKind::Error,
                command_span,
                Vec::new(),
                Some(command.to_owned()),
                PedagogicalGrouping::Atomic,
            );
        };
        self.position += 1;
        let content_start = opening.span.end;
        let mut depth = 1_usize;
        let mut closing = None;
        while let Some(token) = self.tokens.get(self.position) {
            match token.kind {
                TokenKind::BeginGroup => depth += 1,
                TokenKind::EndGroup => {
                    depth -= 1;
                    if depth == 0 {
                        closing = Some(token.span);
                        self.position += 1;
                        break;
                    }
                }
                _ => {}
            }
            self.position += 1;
        }
        let content_end = closing.map_or(self.expanded.expanded.len(), |span| span.start);
        let domain_spans = chemistry_unit_spans(
            &self.expanded.expanded,
            SourceSpan::new(content_start, content_end),
            command == "\\pu",
        );
        let mut parts = Vec::with_capacity(domain_spans.len());
        for span in domain_spans {
            let fragment = span
                .checked_slice(&self.expanded.expanded)
                .unwrap_or_default()
                .to_owned();
            parts.push(self.add_node(
                MathNodeKind::Text(fragment),
                span,
                Vec::new(),
                None,
                PedagogicalGrouping::PreferSelf,
            ));
        }
        let body = self.add_node(
            MathNodeKind::Row(parts.clone()),
            SourceSpan::new(content_start, content_end),
            parts,
            None,
            PedagogicalGrouping::PreferChildren,
        );
        let end = closing.map_or(content_end, |span| span.end);
        self.add_node(
            MathNodeKind::Chemistry(body),
            SourceSpan::new(command_span.start, end),
            vec![body],
            Some(command.to_owned()),
            PedagogicalGrouping::EnclosingConstruct,
        )
    }

    pub(super) fn parse_text(&mut self, command: &str, command_span: SourceSpan) -> NodeId {
        self.skip_whitespace();
        let Some(opening) = self
            .tokens
            .get(self.position)
            .filter(|token| matches!(token.kind, TokenKind::BeginGroup))
            .cloned()
        else {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::MissingArgument,
                    DiagnosticCategory::MissingArgument,
                    format!("`{command}` requires a braced text argument."),
                    Some(self.expanded.original_span_for(command_span)),
                )
                .with_repair_hint("Add text in `{...}`."),
            );
            return self.add_node(
                MathNodeKind::Error,
                command_span,
                Vec::new(),
                Some(command.to_owned()),
                PedagogicalGrouping::Atomic,
            );
        };
        self.position += 1;
        let content_start = opening.span.end;
        let mut depth = 1_usize;
        let mut closing = None;
        while let Some(token) = self.tokens.get(self.position) {
            match token.kind {
                TokenKind::BeginGroup => depth += 1,
                TokenKind::EndGroup => {
                    depth -= 1;
                    if depth == 0 {
                        closing = Some(token.span);
                        self.position += 1;
                        break;
                    }
                }
                _ => {}
            }
            self.position += 1;
        }
        let content_end = closing.map_or(self.expanded.expanded.len(), |span| span.start);
        let text = self
            .expanded
            .expanded
            .get(content_start..content_end)
            .unwrap_or_default()
            .to_owned();
        let end = closing.map_or(content_end, |span| span.end);
        self.add_node(
            MathNodeKind::Text(text),
            SourceSpan::new(command_span.start, end),
            Vec::new(),
            Some(command.to_owned()),
            PedagogicalGrouping::PreferSelf,
        )
    }

    pub(super) fn parse_delimited(&mut self, command_span: SourceSpan) -> NodeId {
        self.skip_whitespace();
        let (left, left_end) = self.parse_delimiter_token().unwrap_or_else(|| {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::MissingArgument,
                    DiagnosticCategory::MissingArgument,
                    "`\\left` requires a delimiter.",
                    Some(self.expanded.original_span_for(command_span)),
                )
                .with_repair_hint("Add a delimiter after `\\left`."),
            );
            (Delimiter(".".to_owned()), command_span.end)
        });
        let body = self.parse_row(Stop::RightDelimiter);
        let mut right = Delimiter(".".to_owned());
        let mut end = self.node_end(body, left_end);
        let has_right = matches!(
            self.tokens.get(self.position),
            Some(Token { kind: TokenKind::ControlWord(name), .. }) if name == "right"
        );
        if has_right {
            self.position += 1;
            if let Some((delimiter, delimiter_end)) = self.parse_delimiter_token() {
                right = delimiter;
                end = delimiter_end;
            } else {
                self.diagnostics.push(
                    AnswerDiagnostic::error(
                        DiagnosticCode::MissingArgument,
                        DiagnosticCategory::MissingArgument,
                        "`\\right` requires a delimiter.",
                        Some(self.expanded.original_span_for(command_span)),
                    )
                    .with_repair_hint("Add a delimiter after `\\right`."),
                );
            }
        } else {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    DiagnosticCategory::ConstructMismatch,
                    "A `\\left` delimiter is missing its matching `\\right`.",
                    Some(self.expanded.original_span_for(command_span)),
                )
                .with_repair_hint("Add `\\right` and a matching delimiter."),
            );
        }
        self.add_node(
            MathNodeKind::Delimited { left, body, right },
            SourceSpan::new(command_span.start, end),
            vec![body],
            Some("\\left".to_owned()),
            PedagogicalGrouping::EnclosingConstruct,
        )
    }

    fn parse_delimiter_token(&mut self) -> Option<(Delimiter, usize)> {
        self.skip_whitespace();
        let token = self.tokens.get(self.position)?.clone();
        let source = token
            .span
            .checked_slice(&self.expanded.expanded)
            .ok()?
            .to_owned();
        match token.kind {
            TokenKind::Character(_)
            | TokenKind::ControlSymbol(_)
            | TokenKind::ControlWord(_)
            | TokenKind::OptionalBegin
            | TokenKind::OptionalEnd => {
                self.position += 1;
                Some((Delimiter(source), token.span.end))
            }
            _ => None,
        }
    }

    pub(super) fn parse_environment(&mut self, name: &str, opening: SourceSpan) -> NodeId {
        self.position += 1;
        let declared_alignment = (name == "array")
            .then(|| self.consume_array_alignment())
            .flatten();
        if name == "alignat" {
            let _ = self.consume_array_alignment();
        }
        let mut rows: Vec<Vec<NodeId>> = Vec::new();
        let mut row = Vec::new();
        let mut end = opening.end;
        while !self.at_end() {
            if let Some(Token {
                kind: TokenKind::EndEnvironment(end_name),
                span,
            }) = self.tokens.get(self.position)
                && end_name == name
            {
                end = span.end;
                self.position += 1;
                break;
            }
            let cell = self.parse_row(Stop::EnvironmentCell(name));
            row.push(cell);
            match self.tokens.get(self.position).map(|token| &token.kind) {
                Some(TokenKind::AlignmentTab) => self.position += 1,
                Some(TokenKind::RowSeparator) => {
                    self.position += 1;
                    rows.push(std::mem::take(&mut row));
                }
                Some(TokenKind::EndEnvironment(end_name)) if end_name == name => {}
                None => break,
                _ => self.position += 1,
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
        let children: Vec<NodeId> = rows.iter().flatten().copied().collect();
        let environment = EnvironmentKind(name.to_owned());
        let kind = if is_array_environment(name) {
            let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
            MathNodeKind::Array {
                environment,
                rows,
                alignment: declared_alignment
                    .filter(|alignment| !alignment.is_empty())
                    .unwrap_or_else(|| vec![ColumnAlignment::Center; columns]),
            }
        } else {
            let equation_rows = rows
                .into_iter()
                .map(|cells| EquationRow {
                    cells,
                    tag: None,
                    numbered: !matches!(name, "aligned" | "split" | "gathered"),
                })
                .collect();
            MathNodeKind::EquationGroup {
                environment,
                rows: equation_rows,
            }
        };
        self.add_node(
            kind,
            SourceSpan::new(opening.start, end),
            children,
            Some(format!("environment:{name}")),
            PedagogicalGrouping::EnclosingConstruct,
        )
    }

    fn consume_array_alignment(&mut self) -> Option<Vec<ColumnAlignment>> {
        self.skip_whitespace();
        if !self
            .tokens
            .get(self.position)
            .is_some_and(|token| matches!(token.kind, TokenKind::BeginGroup))
        {
            return None;
        }
        self.position += 1;
        let mut depth = 1_usize;
        let mut alignment = Vec::new();
        while let Some(token) = self.tokens.get(self.position) {
            match &token.kind {
                TokenKind::BeginGroup => depth += 1,
                TokenKind::EndGroup => {
                    depth = depth.saturating_sub(1);
                    self.position += 1;
                    if depth == 0 {
                        break;
                    }
                    continue;
                }
                TokenKind::Character(character) if depth == 1 => match character {
                    'l' => alignment.push(ColumnAlignment::Left),
                    'c' => alignment.push(ColumnAlignment::Center),
                    'r' => alignment.push(ColumnAlignment::Right),
                    _ => {}
                },
                _ => {}
            }
            self.position += 1;
        }
        Some(alignment)
    }
}

fn chemistry_unit_spans(source: &str, bounds: SourceSpan, physical_units: bool) -> Vec<SourceSpan> {
    let mut spans = Vec::new();
    let mut cursor = bounds.start;
    while cursor < bounds.end {
        let Some(ch) = source[cursor..bounds.end].chars().next() else {
            break;
        };
        if ch.is_whitespace() {
            cursor += ch.len_utf8();
            continue;
        }
        let start = cursor;
        if matches!(ch, '^' | '_') {
            cursor += ch.len_utf8();
            cursor = consume_group_or_character(source, cursor, bounds.end);
        } else if ch.is_ascii_digit() || (physical_units && matches!(ch, '.' | '-')) {
            cursor = consume_number(source, cursor, bounds.end, physical_units);
        } else if let Some(length) = domain_operator_length(&source[cursor..bounds.end]) {
            cursor += length;
            if source[start..bounds.end].starts_with("->[") {
                cursor = consume_bracket(source, cursor, bounds.end);
            }
        } else if ch.is_alphabetic() {
            cursor += ch.len_utf8();
            while cursor < bounds.end {
                let Some(next) = source[cursor..bounds.end].chars().next() else {
                    break;
                };
                if !next.is_alphabetic() {
                    break;
                }
                cursor += next.len_utf8();
            }
            if !physical_units
                && cursor < bounds.end
                && (source[cursor..bounds.end].starts_with('+')
                    || source[cursor..bounds.end].starts_with('-'))
            {
                cursor += 1;
            }
        } else if ch == '\\' {
            cursor += ch.len_utf8();
            while cursor < bounds.end {
                let Some(next) = source[cursor..bounds.end].chars().next() else {
                    break;
                };
                if !next.is_alphabetic() {
                    break;
                }
                cursor += next.len_utf8();
            }
            while cursor < bounds.end && source[cursor..bounds.end].starts_with('{') {
                cursor = consume_group_or_character(source, cursor, bounds.end);
            }
        } else {
            cursor += ch.len_utf8();
        }
        if cursor > start {
            spans.push(SourceSpan::new(start, cursor.min(bounds.end)));
        }
    }
    spans
}

fn consume_group_or_character(source: &str, cursor: usize, end: usize) -> usize {
    if cursor >= end {
        return cursor;
    }
    if !source[cursor..end].starts_with('{') {
        return source[cursor..end]
            .chars()
            .next()
            .map_or(cursor, |ch| cursor + ch.len_utf8());
    }
    let mut depth = 0_usize;
    for (offset, ch) in source[cursor..end].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return cursor + offset + ch.len_utf8();
                }
            }
            _ => {}
        }
    }
    end
}

fn consume_bracket(source: &str, opening: usize, end: usize) -> usize {
    source[opening..end]
        .find(']')
        .map_or(end, |offset| opening + offset + 1)
}

fn consume_number(source: &str, mut cursor: usize, end: usize, physical_units: bool) -> usize {
    let start = cursor;
    let mut seen_exponent = false;
    while cursor < end {
        let Some(ch) = source[cursor..end].chars().next() else {
            break;
        };
        let accepted = ch.is_ascii_digit()
            || matches!(ch, '.' | ',')
            || (physical_units && matches!(ch, 'e' | 'E') && !seen_exponent)
            || (physical_units
                && matches!(ch, '+' | '-')
                && (cursor == start
                    || source[..cursor].ends_with('e')
                    || source[..cursor].ends_with('E')));
        if !accepted {
            break;
        }
        seen_exponent |= matches!(ch, 'e' | 'E');
        cursor += ch.len_utf8();
    }
    cursor
}

fn domain_operator_length(source: &str) -> Option<usize> {
    ["<=>", "<->", "->>", "->", "<-", "//", "+", "-", "="]
        .into_iter()
        .find(|operator| source.starts_with(operator))
        .map(str::len)
}

fn is_array_environment(name: &str) -> bool {
    matches!(
        name,
        "array"
            | "matrix"
            | "pmatrix"
            | "bmatrix"
            | "Bmatrix"
            | "vmatrix"
            | "Vmatrix"
            | "smallmatrix"
            | "cases"
    )
}
