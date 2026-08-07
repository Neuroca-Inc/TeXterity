use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, DiagnosticSet};

pub const DEFAULT_MAX_INPUT_BYTES: usize = 16_384;
pub const DEFAULT_MAX_NESTING_DEPTH: usize = 128;
const DEFAULT_MAX_TOKENS: usize = 16_384;

/// Half-open UTF-8 byte range in a particular source string.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

impl SourceSpan {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub const fn contains_offset(self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }

    pub const fn contains(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    pub const fn intersects(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub const fn union(self, other: Self) -> Self {
        Self::new(
            if self.start < other.start {
                self.start
            } else {
                other.start
            },
            if self.end > other.end {
                self.end
            } else {
                other.end
            },
        )
    }

    pub fn checked_slice(self, source: &str) -> Result<&str, SourceSpanError> {
        if self.start > self.end || self.end > source.len() {
            return Err(SourceSpanError::OutOfBounds {
                span: self,
                source_len: source.len(),
            });
        }
        source
            .get(self.start..self.end)
            .ok_or(SourceSpanError::NotUtf8Boundary { span: self })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceSpanError {
    OutOfBounds { span: SourceSpan, source_len: usize },
    NotUtf8Boundary { span: SourceSpan },
}

impl fmt::Display for SourceSpanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { span, source_len } => write!(
                formatter,
                "source span {}..{} exceeds source length {source_len}",
                span.start, span.end
            ),
            Self::NotUtf8Boundary { span } => write!(
                formatter,
                "source span {}..{} does not follow UTF-8 boundaries",
                span.start, span.end
            ),
        }
    }
}

impl std::error::Error for SourceSpanError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TokenKind {
    ControlWord(String),
    ControlSymbol(char),
    BeginEnvironment(String),
    EndEnvironment(String),
    Character(char),
    Whitespace,
    BeginGroup,
    EndGroup,
    Superscript,
    Subscript,
    AlignmentTab,
    RowSeparator,
    MathShift,
    OptionalBegin,
    OptionalEnd,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub kind: TokenKind,
    pub span: SourceSpan,
}

impl Token {
    pub fn lexeme<'a>(&self, source: &'a str) -> Result<&'a str, SourceSpanError> {
        self.span.checked_slice(source)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanLimits {
    pub max_input_bytes: usize,
    pub max_nesting_depth: usize,
    pub max_tokens: usize,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: DEFAULT_MAX_INPUT_BYTES,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            max_tokens: DEFAULT_MAX_TOKENS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannedSource {
    source: String,
    tokens: Vec<Token>,
    diagnostics: DiagnosticSet,
    max_observed_nesting: usize,
}

impl ScannedSource {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    pub fn diagnostics(&self) -> &DiagnosticSet {
        &self.diagnostics
    }

    pub const fn max_observed_nesting(&self) -> usize {
        self.max_observed_nesting
    }

    pub fn fragment(&self, span: SourceSpan) -> Result<&str, SourceSpanError> {
        span.checked_slice(&self.source)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SourceScanner {
    limits: ScanLimits,
}

impl SourceScanner {
    pub const fn new(limits: ScanLimits) -> Self {
        Self { limits }
    }

    pub const fn limits(&self) -> ScanLimits {
        self.limits
    }

    pub fn scan(&self, source: &str) -> Result<ScannedSource, DiagnosticSet> {
        if source.len() > self.limits.max_input_bytes {
            return Err(DiagnosticSet::one(
                AnswerDiagnostic::error(
                    DiagnosticCode::InputTooLong,
                    DiagnosticCategory::Bounds,
                    format!(
                        "Input is {} bytes; the configured maximum is {} bytes.",
                        source.len(),
                        self.limits.max_input_bytes
                    ),
                    None,
                )
                .with_repair_hint("Shorten the expression before submitting it."),
            ));
        }

        let mut tokens = Vec::new();
        let mut diagnostics = Vec::new();
        let mut group_stack = Vec::new();
        let mut environment_stack: Vec<(String, SourceSpan)> = Vec::new();
        let mut max_observed_nesting = 0_usize;
        let mut index = 0_usize;

        while index < source.len() {
            if tokens.len() >= self.limits.max_tokens {
                return Err(DiagnosticSet::one(
                    AnswerDiagnostic::error(
                        DiagnosticCode::TooManyTokens,
                        DiagnosticCategory::Bounds,
                        format!(
                            "The expression exceeds the configured limit of {} tokens.",
                            self.limits.max_tokens
                        ),
                        Some(SourceSpan::new(index, source.len())),
                    )
                    .with_repair_hint("Split the expression into smaller exercises."),
                ));
            }

            let character = source[index..]
                .chars()
                .next()
                .expect("index is maintained on UTF-8 character boundaries");
            let end = index + character.len_utf8();
            let span = SourceSpan::new(index, end);

            let token = match character {
                '\\' => {
                    let (kind, token_end) = self.scan_control(source, index, &mut diagnostics);
                    index = token_end;
                    let token_span = SourceSpan::new(span.start, token_end);
                    match &kind {
                        TokenKind::BeginEnvironment(name) => {
                            environment_stack.push((name.clone(), token_span));
                        }
                        TokenKind::EndEnvironment(name) => {
                            if environment_stack
                                .last()
                                .is_some_and(|(open, _)| open == name)
                            {
                                environment_stack.pop();
                            } else {
                                diagnostics.push(
                                    AnswerDiagnostic::error(
                                        DiagnosticCode::UnexpectedEnvironmentEnd,
                                        DiagnosticCategory::EnvironmentMismatch,
                                        format!("Unexpected end of environment `{name}`."),
                                        Some(token_span),
                                    )
                                    .with_repair_hint(format!(
                                        "Add a matching `\\begin{{{name}}}` or correct the environment name."
                                    )),
                                );
                            }
                        }
                        _ => {}
                    }
                    tokens.push(Token {
                        kind,
                        span: token_span,
                    });
                    continue;
                }
                '{' => {
                    group_stack.push(span);
                    max_observed_nesting = max_observed_nesting.max(group_stack.len());
                    if group_stack.len() > self.limits.max_nesting_depth {
                        return Err(DiagnosticSet::one(
                            AnswerDiagnostic::error(
                                DiagnosticCode::NestingTooDeep,
                                DiagnosticCategory::Bounds,
                                format!(
                                    "Grouping exceeds the configured nesting depth of {}.",
                                    self.limits.max_nesting_depth
                                ),
                                Some(span),
                            )
                            .with_repair_hint("Reduce nested groups in this expression."),
                        ));
                    }
                    TokenKind::BeginGroup
                }
                '}' => {
                    if group_stack.pop().is_none() {
                        diagnostics.push(
                            AnswerDiagnostic::error(
                                DiagnosticCode::UnexpectedClosingBrace,
                                DiagnosticCategory::BraceMismatch,
                                "This closing brace has no matching opening brace.",
                                Some(span),
                            )
                            .with_repair_hint(
                                "Remove this brace or add the missing opening brace.",
                            ),
                        );
                    }
                    TokenKind::EndGroup
                }
                '^' => TokenKind::Superscript,
                '_' => TokenKind::Subscript,
                '&' => TokenKind::AlignmentTab,
                '$' => TokenKind::MathShift,
                '[' => TokenKind::OptionalBegin,
                ']' => TokenKind::OptionalEnd,
                value if value.is_whitespace() => {
                    let mut whitespace_end = end;
                    for (relative, next) in source[end..].char_indices() {
                        if !next.is_whitespace() {
                            break;
                        }
                        whitespace_end = end + relative + next.len_utf8();
                    }
                    tokens.push(Token {
                        kind: TokenKind::Whitespace,
                        span: SourceSpan::new(index, whitespace_end),
                    });
                    index = whitespace_end;
                    continue;
                }
                value => TokenKind::Character(value),
            };
            tokens.push(Token { kind: token, span });
            index = end;
        }

        for opening in group_stack {
            diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::UnclosedOpeningBrace,
                    DiagnosticCategory::BraceMismatch,
                    "This opening brace is not closed.",
                    Some(opening),
                )
                .with_repair_hint("Add a matching `}`."),
            );
        }
        for (name, opening) in environment_stack {
            diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::UnclosedEnvironment,
                    DiagnosticCategory::EnvironmentMismatch,
                    format!("Environment `{name}` is not closed."),
                    Some(opening),
                )
                .with_repair_hint(format!("Add `\\end{{{name}}}`.")),
            );
        }

        Ok(ScannedSource {
            source: source.to_owned(),
            tokens,
            diagnostics: DiagnosticSet::new(diagnostics),
            max_observed_nesting,
        })
    }

    fn scan_control(
        &self,
        source: &str,
        start: usize,
        diagnostics: &mut Vec<AnswerDiagnostic>,
    ) -> (TokenKind, usize) {
        let after_slash = start + 1;
        if after_slash >= source.len() {
            diagnostics.push(
                AnswerDiagnostic::error(
                    DiagnosticCode::DanglingEscape,
                    DiagnosticCategory::Lexical,
                    "A trailing backslash does not name a command.",
                    Some(SourceSpan::new(start, source.len())),
                )
                .with_repair_hint("Type a command name or remove the trailing backslash."),
            );
            return (TokenKind::ControlSymbol('\\'), source.len());
        }

        let next = source[after_slash..]
            .chars()
            .next()
            .expect("source has content after slash");
        if next == '\\' {
            return (TokenKind::RowSeparator, after_slash + 1);
        }
        if !next.is_ascii_alphabetic() && next != '@' {
            return (
                TokenKind::ControlSymbol(next),
                after_slash + next.len_utf8(),
            );
        }

        let mut end = after_slash;
        for (relative, character) in source[after_slash..].char_indices() {
            if !character.is_ascii_alphabetic() && character != '@' {
                break;
            }
            end = after_slash + relative + character.len_utf8();
        }
        let name = &source[after_slash..end];

        if (name == "begin" || name == "end")
            && let Some((environment, environment_end)) = scan_environment_name(source, end)
        {
            let kind = if name == "begin" {
                TokenKind::BeginEnvironment(environment)
            } else {
                TokenKind::EndEnvironment(environment)
            };
            return (kind, environment_end);
        }

        (TokenKind::ControlWord(name.to_owned()), end)
    }
}

fn scan_environment_name(source: &str, start: usize) -> Option<(String, usize)> {
    if source.as_bytes().get(start) != Some(&b'{') {
        return None;
    }
    let content_start = start + 1;
    let close_offset = source[content_start..].find('}')?;
    let content_end = content_start + close_offset;
    let name = &source[content_start..content_end];
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '*' | '-'))
    {
        return None;
    }
    Some((name.to_owned(), content_end + 1))
}

pub fn scan(source: &str) -> Result<ScannedSource, DiagnosticSet> {
    SourceScanner::default().scan(source)
}

#[cfg(test)]
mod tests;
