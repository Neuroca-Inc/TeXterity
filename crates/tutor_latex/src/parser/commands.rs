use crate::{
    AccentKind, AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, Limits, MathNodeKind,
    MathStyleChange, NodeId, OperatorSymbol, PedagogicalGrouping, SourceSpan, TokenKind,
};

use super::state::ParserState;

impl ParserState {
    pub(super) fn parse_command(&mut self, name: &str, command_span: SourceSpan) -> Option<NodeId> {
        self.position += 1;
        let full_name = format!("\\{name}");
        match name {
            "frac" | "dfrac" | "tfrac" => {
                let numerator = self.required_argument(&full_name, 1, command_span)?;
                let denominator = self.required_argument(&full_name, 2, command_span)?;
                let end = self.node_end(denominator, command_span.end);
                Some(self.add_node(
                    MathNodeKind::Fraction {
                        numerator,
                        denominator,
                    },
                    SourceSpan::new(command_span.start, end),
                    vec![numerator, denominator],
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "binom" => {
                let upper = self.required_argument(&full_name, 1, command_span)?;
                let lower = self.required_argument(&full_name, 2, command_span)?;
                let end = self.node_end(lower, command_span.end);
                Some(self.add_node(
                    MathNodeKind::Binomial { upper, lower },
                    SourceSpan::new(command_span.start, end),
                    vec![upper, lower],
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "sqrt" => {
                let index = self.optional_argument();
                let radicand = self.required_argument(&full_name, 1, command_span)?;
                let mut children = Vec::new();
                children.extend(index);
                children.push(radicand);
                let end = self.node_end(radicand, command_span.end);
                Some(self.add_node(
                    MathNodeKind::Radical { index, radicand },
                    SourceSpan::new(command_span.start, end),
                    children,
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "sum" | "prod" | "coprod" | "bigoplus" | "lim" | "liminf" | "limsup" | "sup"
            | "inf" | "int" | "iint" | "iiint" | "oint" => Some(self.add_node(
                MathNodeKind::Operator {
                    symbol: OperatorSymbol(full_name.clone()),
                    limits: Limits::Automatic,
                },
                command_span,
                Vec::new(),
                Some(full_name),
                PedagogicalGrouping::Atomic,
            )),
            "hat" | "widehat" | "bar" | "overline" | "underline" | "tilde" | "widetilde"
            | "dot" | "ddot" | "vec" | "overrightarrow" | "overbrace" | "underbrace" | "cancel" => {
                let body = self.required_argument(&full_name, 1, command_span)?;
                let end = self.node_end(body, command_span.end);
                Some(self.add_node(
                    MathNodeKind::Accent {
                        kind: accent_kind(name),
                        body,
                    },
                    SourceSpan::new(command_span.start, end),
                    vec![body],
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "overset" | "underset" => {
                let annotation = self.required_argument(&full_name, 1, command_span)?;
                let base = self.required_argument(&full_name, 2, command_span)?;
                let (under, over) = if name == "overset" {
                    (None, Some(annotation))
                } else {
                    (Some(annotation), None)
                };
                let end = self.node_end(base, command_span.end);
                Some(self.add_node(
                    MathNodeKind::UnderOver { base, under, over },
                    SourceSpan::new(command_span.start, end),
                    vec![base, annotation],
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "left" => Some(self.parse_delimited(command_span)),
            "text" | "operatorname" => Some(self.parse_text(&full_name, command_span)),
            "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal" | "mathfrak" | "mathsf"
            | "mathtt" | "boldsymbol" | "displaystyle" | "textstyle" | "scriptstyle"
            | "scriptscriptstyle" => {
                let body = self.required_argument(&full_name, 1, command_span)?;
                let end = self.node_end(body, command_span.end);
                Some(self.add_node(
                    MathNodeKind::Style {
                        style: math_style(name),
                        body,
                    },
                    SourceSpan::new(command_span.start, end),
                    vec![body],
                    Some(full_name),
                    PedagogicalGrouping::EnclosingConstruct,
                ))
            }
            "ce" | "pu" => Some(self.parse_chemistry(&full_name, command_span)),
            "tag" => {
                if self
                    .tokens
                    .get(self.position)
                    .is_some_and(|token| matches!(token.kind, TokenKind::Character('*')))
                {
                    self.position += 1;
                }
                let argument = self.required_argument(&full_name, 1, command_span)?;
                let end = self.node_end(argument, command_span.end);
                Some(self.command_node(
                    full_name,
                    SourceSpan::new(command_span.start, end),
                    Vec::new(),
                    vec![argument],
                ))
            }
            "pmod" | "phantom" | "vphantom" | "hphantom" | "smash" | "bra" | "ket" | "braket"
            | "AxiomC" | "UnaryInfC" | "BinaryInfC" => {
                let argument = self.required_argument(&full_name, 1, command_span)?;
                let end = self.node_end(argument, command_span.end);
                Some(self.command_node(
                    full_name,
                    SourceSpan::new(command_span.start, end),
                    Vec::new(),
                    vec![argument],
                ))
            }
            "xrightarrow" | "xleftarrow" => {
                let optional = self.optional_argument();
                let argument = self.required_argument(&full_name, 1, command_span)?;
                let end = self.node_end(argument, command_span.end);
                Some(self.command_node(
                    full_name,
                    SourceSpan::new(command_span.start, end),
                    optional.into_iter().collect(),
                    vec![argument],
                ))
            }
            _ => Some(self.command_node(full_name, command_span, Vec::new(), Vec::new())),
        }
    }

    pub(super) fn required_argument(
        &mut self,
        command: &str,
        argument: usize,
        command_span: SourceSpan,
    ) -> Option<NodeId> {
        self.skip_whitespace();
        if self.at_end()
            || matches!(
                self.tokens[self.position].kind,
                TokenKind::EndGroup
                    | TokenKind::EndEnvironment(_)
                    | TokenKind::AlignmentTab
                    | TokenKind::RowSeparator
            )
        {
            self.diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::MissingArgument,
                    DiagnosticCategory::MissingArgument,
                    format!("`{command}` is missing required argument {argument}."),
                    Some(self.expanded.original_span_for(command_span)),
                )
                .with_repair_hint("Supply the missing argument in braces."),
            );
            return None;
        }
        self.parse_argument_atom()
    }

    fn optional_argument(&mut self) -> Option<NodeId> {
        self.skip_whitespace();
        if !self
            .tokens
            .get(self.position)
            .is_some_and(|token| matches!(token.kind, TokenKind::OptionalBegin))
        {
            return None;
        }
        let opening = self.tokens[self.position].span;
        self.position += 1;
        let mut children = Vec::new();
        while !self.at_end() && !matches!(self.tokens[self.position].kind, TokenKind::OptionalEnd) {
            self.skip_whitespace();
            if matches!(
                self.tokens.get(self.position).map(|token| &token.kind),
                Some(TokenKind::OptionalEnd)
            ) {
                break;
            }
            let atom = self.parse_argument_atom()?;
            children.push(atom);
        }
        let closing = self
            .tokens
            .get(self.position)
            .and_then(|token| matches!(token.kind, TokenKind::OptionalEnd).then_some(token.span));
        if closing.is_some() {
            self.position += 1;
        }
        let end = closing.map_or(opening.end, |span| span.end);
        let row = self.add_node(
            MathNodeKind::Row(children.clone()),
            SourceSpan::new(opening.end, closing.map_or(end, |span| span.start)),
            children,
            None,
            PedagogicalGrouping::PreferChildren,
        );
        Some(self.add_node(
            MathNodeKind::Group(row),
            SourceSpan::new(opening.start, end),
            vec![row],
            None,
            PedagogicalGrouping::PreferChildren,
        ))
    }

    fn parse_argument_atom(&mut self) -> Option<NodeId> {
        let atom = self.parse_atom()?;
        Some(self.parse_scripts(atom))
    }
}

fn accent_kind(name: &str) -> AccentKind {
    match name {
        "hat" => AccentKind::Hat,
        "widehat" => AccentKind::WideHat,
        "bar" => AccentKind::Bar,
        "overline" => AccentKind::Overline,
        "underline" => AccentKind::Underline,
        "tilde" => AccentKind::Tilde,
        "widetilde" => AccentKind::WideTilde,
        "dot" => AccentKind::Dot,
        "ddot" => AccentKind::DoubleDot,
        "vec" | "overrightarrow" => AccentKind::Vector,
        "overbrace" => AccentKind::OverBrace,
        "underbrace" => AccentKind::UnderBrace,
        "cancel" => AccentKind::Cancel,
        other => AccentKind::Named(other.to_owned()),
    }
}

fn math_style(name: &str) -> MathStyleChange {
    match name {
        "displaystyle" => MathStyleChange::Display,
        "textstyle" => MathStyleChange::Text,
        "scriptstyle" => MathStyleChange::Script,
        "scriptscriptstyle" => MathStyleChange::ScriptScript,
        "mathrm" => MathStyleChange::Roman,
        "mathbf" => MathStyleChange::Bold,
        "mathit" => MathStyleChange::Named("italic".to_owned()),
        "mathbb" => MathStyleChange::Blackboard,
        "mathcal" => MathStyleChange::Calligraphic,
        "mathfrak" => MathStyleChange::Fraktur,
        "mathsf" => MathStyleChange::SansSerif,
        "mathtt" => MathStyleChange::Monospace,
        "boldsymbol" => MathStyleChange::Named("bold-symbol".to_owned()),
        other => MathStyleChange::Named(other.to_owned()),
    }
}
