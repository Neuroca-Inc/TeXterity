use crate::{
    AnswerDiagnostic, CommandCall, DiagnosticCategory, DiagnosticCode, ExpandedSource, MathNode,
    MathNodeKind, NodeId, PedagogicalGrouping, SourceSpan, Symbol, Token, TokenKind,
};

#[derive(Clone, Copy)]
pub(super) enum Stop<'a> {
    EndOfInput,
    EndGroup,
    RightDelimiter,
    EnvironmentCell(&'a str),
}

pub(super) struct ParserState {
    pub(super) expanded: ExpandedSource,
    pub(super) tokens: Vec<Token>,
    pub(super) position: usize,
    pub(super) nodes: Vec<MathNode>,
    pub(super) diagnostics: Vec<AnswerDiagnostic>,
    pub(super) max_nodes: usize,
}

impl ParserState {
    pub(super) fn new(expanded: ExpandedSource, tokens: Vec<Token>, max_nodes: usize) -> Self {
        Self {
            expanded,
            tokens,
            position: 0,
            nodes: Vec::new(),
            diagnostics: Vec::new(),
            max_nodes,
        }
    }

    pub(super) fn parse_row(&mut self, stop: Stop<'_>) -> NodeId {
        let start = self.current_span().map_or_else(
            || SourceSpan::new(self.expanded.expanded.len(), self.expanded.expanded.len()),
            |span| SourceSpan::new(span.start, span.start),
        );
        let mut children = Vec::new();
        while !self.at_stop(stop) {
            self.skip_whitespace();
            if self.at_stop(stop) {
                break;
            }
            let before = self.position;
            if let Some(atom) = self.parse_atom() {
                children.push(self.parse_scripts(atom));
            }
            if self.position == before {
                let span = self.current_span();
                self.diagnostics.push(AnswerDiagnostic::error(
                    DiagnosticCode::UnexpectedToken,
                    DiagnosticCategory::Lexical,
                    "This token is not valid at this position.",
                    span.map(|value| self.expanded.original_span_for(value)),
                ));
                self.position += 1;
            }
        }
        let end = children.last().map_or(start.end, |id| {
            self.node(*id)
                .expanded_span
                .map_or(start.end, |span| span.end)
        });
        self.add_node(
            MathNodeKind::Row(children.clone()),
            SourceSpan::new(start.start, end),
            children,
            None,
            PedagogicalGrouping::PreferChildren,
        )
    }

    pub(super) fn parse_atom(&mut self) -> Option<NodeId> {
        let token = self.tokens.get(self.position)?.clone();
        match token.kind {
            TokenKind::Character(character) => {
                self.position += 1;
                Some(self.add_node(
                    MathNodeKind::Symbol(Symbol {
                        source: character.to_string(),
                    }),
                    token.span,
                    Vec::new(),
                    None,
                    PedagogicalGrouping::Atomic,
                ))
            }
            TokenKind::ControlSymbol(character) => {
                self.position += 1;
                let name = format!("\\{character}");
                Some(self.command_node(name, token.span, Vec::new(), Vec::new()))
            }
            TokenKind::ControlWord(name) => self.parse_command(&name, token.span),
            TokenKind::BeginGroup => Some(self.parse_group()),
            TokenKind::BeginEnvironment(name) => Some(self.parse_environment(&name, token.span)),
            TokenKind::MathShift => {
                self.position += 1;
                self.parse_atom()
            }
            TokenKind::OptionalBegin | TokenKind::OptionalEnd => {
                self.position += 1;
                let source = token
                    .span
                    .checked_slice(&self.expanded.expanded)
                    .unwrap_or_default()
                    .to_owned();
                Some(self.add_node(
                    MathNodeKind::Symbol(Symbol { source }),
                    token.span,
                    Vec::new(),
                    None,
                    PedagogicalGrouping::Atomic,
                ))
            }
            TokenKind::AlignmentTab | TokenKind::RowSeparator => None,
            TokenKind::EndGroup | TokenKind::EndEnvironment(_) => None,
            TokenKind::Superscript | TokenKind::Subscript => {
                self.position += 1;
                self.diagnostics.push(
                    AnswerDiagnostic::error(
                        DiagnosticCode::UnexpectedToken,
                        DiagnosticCategory::ConstructMismatch,
                        "A script marker needs a base on its left.",
                        Some(self.expanded.original_span_for(token.span)),
                    )
                    .with_repair_hint("Place `^` or `_` after the symbol it modifies."),
                );
                Some(self.add_node(
                    MathNodeKind::Error,
                    token.span,
                    Vec::new(),
                    None,
                    PedagogicalGrouping::Atomic,
                ))
            }
            TokenKind::Whitespace => {
                self.position += 1;
                self.parse_atom()
            }
        }
    }

    fn parse_group(&mut self) -> NodeId {
        let opening = self.tokens[self.position].span;
        self.position += 1;
        let body = self.parse_row(Stop::EndGroup);
        let closing = self
            .tokens
            .get(self.position)
            .and_then(|token| matches!(token.kind, TokenKind::EndGroup).then_some(token.span));
        if closing.is_some() {
            self.position += 1;
        } else {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::UnclosedOpeningBrace,
                    DiagnosticCategory::BraceMismatch,
                    "This group is missing its closing brace.",
                    Some(self.expanded.original_span_for(opening)),
                )
                .with_repair_hint("Add a matching `}`."),
            );
        }
        let end = closing.map_or_else(
            || {
                self.node(body)
                    .expanded_span
                    .map_or(opening.end, |span| span.end)
            },
            |span| span.end,
        );
        self.add_node(
            MathNodeKind::Group(body),
            SourceSpan::new(opening.start, end),
            vec![body],
            None,
            PedagogicalGrouping::PreferChildren,
        )
    }

    pub(super) fn parse_scripts(&mut self, base: NodeId) -> NodeId {
        let mut sub = None;
        let mut sup = None;
        let mut end = self.node(base).expanded_span.map_or(0, |span| span.end);
        let start = self.node(base).expanded_span.map_or(end, |span| span.start);

        loop {
            self.skip_whitespace();
            let Some(token) = self.tokens.get(self.position).cloned() else {
                break;
            };
            if matches!(token.kind, TokenKind::Character('\'')) {
                let prime_start = token.span.start;
                let mut prime_end = token.span.end;
                while let Some(Token {
                    kind: TokenKind::Character('\''),
                    span,
                }) = self.tokens.get(self.position)
                {
                    prime_end = span.end;
                    self.position += 1;
                }
                let prime_span = SourceSpan::new(prime_start, prime_end);
                let spelling = prime_span
                    .checked_slice(&self.expanded.expanded)
                    .unwrap_or_default()
                    .to_owned();
                let prime = self.add_node(
                    MathNodeKind::Text(spelling),
                    prime_span,
                    Vec::new(),
                    None,
                    PedagogicalGrouping::PreferSelf,
                );
                let wrapper = self.add_node(
                    MathNodeKind::Group(prime),
                    prime_span,
                    vec![prime],
                    None,
                    PedagogicalGrouping::PreferSelf,
                );
                end = prime_end;
                sup = Some(wrapper);
                continue;
            }
            let is_sup = matches!(token.kind, TokenKind::Superscript);
            if !is_sup && !matches!(token.kind, TokenKind::Subscript) {
                break;
            }
            self.position += 1;
            self.skip_whitespace();
            let Some(argument) = self.parse_atom() else {
                self.diagnostics.push(
                    AnswerDiagnostic::error(
                        DiagnosticCode::MissingArgument,
                        DiagnosticCategory::MissingArgument,
                        if is_sup {
                            "The superscript marker is missing its script."
                        } else {
                            "The subscript marker is missing its script."
                        },
                        Some(self.expanded.original_span_for(token.span)),
                    )
                    .with_repair_hint("Add a symbol or braced group after the script marker."),
                );
                break;
            };
            let wrapper = self.script_fragment_wrapper(token.span, argument);
            end = self
                .node(wrapper)
                .expanded_span
                .map_or(end, |span| span.end);
            if is_sup {
                sup = Some(wrapper);
            } else {
                sub = Some(wrapper);
            }
        }

        if sub.is_none() && sup.is_none() {
            return base;
        }
        let mut children = vec![base];
        children.extend(sub);
        children.extend(sup);
        self.add_node(
            MathNodeKind::Scripts { base, sub, sup },
            SourceSpan::new(start, end),
            children,
            None,
            PedagogicalGrouping::EnclosingConstruct,
        )
    }

    fn script_fragment_wrapper(&mut self, marker: SourceSpan, argument: NodeId) -> NodeId {
        let argument_span = self
            .node(argument)
            .expanded_span
            .unwrap_or(SourceSpan::new(marker.end, marker.end));
        self.add_node(
            MathNodeKind::Group(argument),
            SourceSpan::new(marker.start, argument_span.end),
            vec![argument],
            None,
            PedagogicalGrouping::PreferSelf,
        )
    }

    pub(super) fn command_node(
        &mut self,
        name: String,
        span: SourceSpan,
        optional_arguments: Vec<NodeId>,
        arguments: Vec<NodeId>,
    ) -> NodeId {
        let mut children = optional_arguments.clone();
        children.extend(arguments.iter().copied());
        self.add_node(
            MathNodeKind::Command(CommandCall {
                name: name.clone(),
                optional_arguments,
                arguments,
            }),
            span,
            children,
            Some(name),
            PedagogicalGrouping::Atomic,
        )
    }

    pub(super) fn add_node(
        &mut self,
        kind: MathNodeKind,
        expanded_span: SourceSpan,
        children: Vec<NodeId>,
        command_registry_link: Option<String>,
        grouping: PedagogicalGrouping,
    ) -> NodeId {
        if self.nodes.len() >= self.max_nodes || self.nodes.len() > u32::MAX as usize {
            self.diagnostics.push(AnswerDiagnostic::error(
                DiagnosticCode::TooManyTokens,
                DiagnosticCategory::Bounds,
                format!("The syntax tree exceeds {} nodes.", self.max_nodes),
                Some(self.expanded.original_span_for(expanded_span)),
            ));
            return NodeId(0);
        }
        let id = NodeId(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        let original_span = self.expanded.original_span_for(expanded_span);
        let expansion_provenance = self.expanded.provenance_for(expanded_span);
        self.nodes.push(MathNode {
            id,
            kind,
            original_span,
            expanded_span: Some(expanded_span),
            expansion_provenance,
            parent: None,
            children: children.clone(),
            skill_ids: Vec::new(),
            command_registry_link,
            pedagogical_grouping: grouping,
            layout_region_ids: Vec::new(),
        });
        for child in children {
            if let Some(child_node) = self.nodes.get_mut(child.index()) {
                child_node.parent = Some(id);
            }
        }
        id
    }

    pub(super) fn node(&self, id: NodeId) -> &MathNode {
        &self.nodes[id.index()]
    }

    pub(super) fn node_end(&self, id: NodeId, fallback: usize) -> usize {
        self.node(id)
            .expanded_span
            .map_or(fallback, |span| span.end)
    }

    pub(super) fn skip_whitespace(&mut self) {
        while self
            .tokens
            .get(self.position)
            .is_some_and(|token| matches!(token.kind, TokenKind::Whitespace))
        {
            self.position += 1;
        }
    }

    pub(super) fn current_span(&self) -> Option<SourceSpan> {
        self.tokens.get(self.position).map(|token| token.span)
    }

    pub(super) fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    fn at_stop(&self, stop: Stop<'_>) -> bool {
        let Some(token) = self.tokens.get(self.position) else {
            return true;
        };
        match stop {
            Stop::EndOfInput => false,
            Stop::EndGroup => matches!(token.kind, TokenKind::EndGroup),
            Stop::RightDelimiter => {
                matches!(&token.kind, TokenKind::ControlWord(name) if name == "right")
            }
            Stop::EnvironmentCell(name) => match &token.kind {
                TokenKind::AlignmentTab | TokenKind::RowSeparator => true,
                TokenKind::EndEnvironment(end_name) => end_name == name,
                _ => false,
            },
        }
    }
}
