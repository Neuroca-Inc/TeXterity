#![forbid(unsafe_code)]
//! Renderer-independent LaTeX language services for TeXterity.
//!
//! This crate owns exact source spans, the tutor syntax tree, bounded curriculum
//! macros, normalization, structural grading, diagnostics, and the DTOs shared
//! with content and renderer adapters. It deliberately has no GUI, storage, or
//! renderer dependency.

mod ast;
mod capability;
mod diagnostic;
mod grading;
mod macro_profile;
mod metadata;
mod normalize;
mod parser;
mod selector;
mod source;

pub use ast::{
    AccentKind, Ancestors, ColumnAlignment, CommandCall, Delimiter, Descendants, EnvironmentKind,
    EquationRow, LayoutRegionId, Limits, MathNode, MathNodeKind, MathStyleChange, MathTree, NodeId,
    NodeKindTag, OperatorSymbol, PedagogicalGrouping, ProofTreeNode, Symbol, TreeInvariantError,
};
pub use capability::{
    ArgumentKind, CapabilityGap, CapabilityRegistry, CapabilityReport, CapabilityStatus,
    CommandArgument, CommandCapability, CommandExample, LiveCapabilityError, RegistryError,
};
pub use diagnostic::{
    AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, DiagnosticSet, Severity,
};
pub use grading::{GradeMatch, GradeResult, Grader, GradingRequest, SourceRequirement, grade};
pub use macro_profile::{
    BuiltinProfile, ExpandedSource, ExpansionMappingKind, ExpansionProvenance, ExpansionSegment,
    MacroDefinition, MacroExpansionError, MacroLimits, MacroProfile, MacroProfileError,
    MacroProfiles,
};
pub use metadata::{
    DisplayItemId, HitRegionMetadata, HoverRevealPolicy, NodeHintOverride, TooltipMetadata,
};
pub use normalize::{NormalizationOptions, NormalizedAnswer, Strictness, normalize};
pub use parser::{LatexParser, ParserLimits, parse, parse_with_profile};
pub use selector::{NodeSelector, SelectorError};
pub use source::{
    DEFAULT_MAX_INPUT_BYTES, DEFAULT_MAX_NESTING_DEPTH, ScanLimits, ScannedSource, SourceScanner,
    SourceSpan, SourceSpanError, Token, TokenKind, scan,
};
