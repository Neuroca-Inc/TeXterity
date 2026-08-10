use super::{ArgumentKind, CapabilityStatus, CommandArgument, CommandCapability, CommandExample};

mod command_data;
mod family_data;

use command_data::*;
use family_data::*;

pub(super) struct Spec {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) category: &'static str,
    pub(super) status: CapabilityStatus,
}

pub(super) fn builtin_commands() -> Vec<CommandCapability> {
    let mut commands = Vec::new();
    commands.extend(SYNTAX.iter().map(spec_command));
    commands.extend(FAMILY_CAPABILITIES.iter().map(spec_command));
    commands.extend(NATIVE_COMMANDS.iter().map(native_command));
    commands.extend(NATIVE_ENVIRONMENTS.iter().map(|name| {
        let id = format!("environment:{name}");
        command(&id, name, "environment", CapabilityStatus::Native)
    }));
    commands.extend(MACRO_COMMANDS.iter().map(macro_command));
    commands.extend(DOCUMENT_ONLY.iter().map(|name| {
        command(
            name,
            name,
            "document",
            CapabilityStatus::TectonicValidationOnly,
        )
    }));
    commands.extend(
        UNSUPPORTED
            .iter()
            .map(|name| command(name, name, "excluded", CapabilityStatus::Unsupported)),
    );
    enrich_structured_commands(&mut commands);
    enrich_learning_aliases(&mut commands);
    commands
}

fn spec_command(spec: &Spec) -> CommandCapability {
    command(spec.id, spec.name, spec.category, spec.status)
}

fn native_command(name: &&str) -> CommandCapability {
    command(name, name, command_category(name), CapabilityStatus::Native)
}

fn command(
    canonical: &str,
    display_name: &str,
    category: &str,
    status: CapabilityStatus,
) -> CommandCapability {
    CommandCapability {
        canonical: canonical.to_owned(),
        aliases: Vec::new(),
        display_name: display_name.to_owned(),
        category: category.to_owned(),
        explanation: format!("Tested TeXterity {category} capability `{canonical}`."),
        skills: Vec::new(),
        capability_status: status,
        arguments: Vec::new(),
        examples: Vec::new(),
        macro_profile: None,
        expansion: None,
        equivalent_aliases_for_learning: Vec::new(),
    }
}

fn macro_command(spec: &(&str, &str, &str, u8)) -> CommandCapability {
    let &(name, profile, expansion, argument_count) = spec;
    let mut result = command(name, name, "bounded_macro", CapabilityStatus::MacroExpanded);
    result.macro_profile = Some(profile.to_owned());
    result.expansion = Some(expansion.to_owned());
    result.arguments = (1..=argument_count)
        .map(|index| CommandArgument {
            name: format!("argument_{index}"),
            kind: ArgumentKind::RequiredGroup,
        })
        .collect();
    result
}

fn enrich_structured_commands(commands: &mut [CommandCapability]) {
    if let Some(fraction) = commands
        .iter_mut()
        .find(|entry| entry.canonical == "\\frac")
    {
        fraction.display_name = "Fraction".to_owned();
        fraction.arguments = vec![required("numerator"), required("denominator")];
        fraction.examples.push(CommandExample {
            source: "\\frac{a}{b}".to_owned(),
            description: "a divided by b".to_owned(),
        });
    }
    if let Some(root) = commands
        .iter_mut()
        .find(|entry| entry.canonical == "\\sqrt")
    {
        root.display_name = "Root".to_owned();
        root.arguments = vec![
            CommandArgument {
                name: "index".to_owned(),
                kind: ArgumentKind::OptionalGroup,
            },
            required("radicand"),
        ];
    }
    if let Some(bra) = commands.iter_mut().find(|entry| entry.canonical == "\\bra") {
        bra.display_name = "Bra".to_owned();
        bra.explanation =
            "Typesets a bra vector through the bounded physics.quantum profile.".to_owned();
        bra.examples.push(CommandExample {
            source: "\\bra{\\psi}".to_owned(),
            description: "bra state psi".to_owned(),
        });
    }
}

fn enrich_learning_aliases(commands: &mut [CommandCapability]) {
    for (canonical, aliases) in [
        ("\\leq", &["\\le"][..]),
        ("\\geq", &["\\ge"][..]),
        ("\\neq", &["\\ne"][..]),
        ("\\to", &["\\rightarrow"][..]),
        ("\\land", &["\\wedge"][..]),
        ("\\lor", &["\\vee"][..]),
        ("\\Vert", &["\\lVert", "\\rVert"][..]),
        ("\\notag", &["\\nonumber"][..]),
    ] {
        let command = commands
            .iter_mut()
            .find(|entry| entry.canonical == canonical)
            .unwrap_or_else(|| panic!("missing canonical learning alias command {canonical}"));
        command.equivalent_aliases_for_learning =
            aliases.iter().map(|alias| (*alias).to_owned()).collect();
    }
}

fn required(name: &str) -> CommandArgument {
    CommandArgument {
        name: name.to_owned(),
        kind: ArgumentKind::RequiredGroup,
    }
}

fn command_category(name: &str) -> &'static str {
    if ACCENTS.contains(&name) {
        "accent"
    } else if STYLES.contains(&name) {
        "style"
    } else if LARGE_OPERATORS.contains(&name) {
        "large_operator"
    } else if RELATIONS.contains(&name) {
        "relation"
    } else if DELIMITERS.contains(&name) {
        "delimiter"
    } else if SPACING.contains(&name) {
        "spacing"
    } else if PROOF_COMMANDS.contains(&name) {
        "proof"
    } else if matches!(name, "\\ce" | "\\pu") {
        "science"
    } else {
        "symbol_or_structure"
    }
}
